// collect-items — tier 1 of the /items product pipeline.
//
// WHAT THIS DOES
//   One call per store to `inventory-product-performance`, page size 500, and keeps the
//   top 100 products by units_sold that are NOT lottery. Emits one compact JSON record
//   per store plus a combined ranking across the fleet.
//
// WHY ONE CALL AND NOT PAGINATION
//   Measured 2026-11-12 on six stores: a single limit=500 page ALWAYS contains at least
//   100 non-lottery products, including the store where lottery was 25 of its top 100.
//   Paging deeper would cost 4x the calls for rows this tier discards anyway.
//
// WHY LOTTERY IS FILTERED CLIENT-SIDE
//   `?exclude_department=LOTTERY`, `?department=...` and `?departments=...` are all
//   SILENTLY IGNORED by the API — verified, all four variants returned the identical
//   rows. So the cut has to happen here. It is a clean cut: department_name == "LOTTERY"
//   and a description regex found ZERO lottery rows hiding in other departments.
//
// WHY THE WINDOW IS PINNED
//   Without date_from/date_to the endpoint returns a rolling 90-day window, and the
//   window_to differs per store (three different values across a six-store sample).
//   A cross-store ranking built on drifting windows compares different periods. So
//   --from/--to are REQUIRED and are passed explicitly on every call.
//
// COMBINED RANKING: UPC-FIRST IDENTITY (owner decision 2026-11-12)
//   item_key is per-store (17 of 2,132 shared) and cannot identify a product across
//   stores. Identity is therefore:
//     1. a *plausible* UPC (8-14 digits, not a placeholder) -> "upc:<digits>"
//     2. otherwise normalised description + department    -> "desc:<dept>|<desc>"
//   Options A (description only) and B (description+upc always) were both measured and
//   rejected: A merges 12 different products into one row (the label "hp" carries 12
//   distinct UPCs), B never merges anything at all.
//
// RANKINGS ONLY, NO MONEY
//   Per owner decision, this emits store counts and rank positions, never a revenue or
//   units total summed across stores. An imperfect identity makes a count robust and a
//   summed dollar figure wrong.
//
// POLICY: the five-endpoint rule is enforced in code before every request.

use anyhow::{bail, Context, Result};
use chrono::NaiveDate;
use futures::stream::{self, StreamExt};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration as StdDuration, Instant};
use tokio::sync::Semaphore;

const ALLOWED: [&str; 5] = [
    "sales-by-week",
    "sales-by-department",
    "inventory-product-performance",
    "fuel-summary",
    "fuel-hourly-demand",
];

/// Hard ceiling: the five-endpoint rule is policy, not configuration. A URL that is not
/// one of the five panics before a socket opens.
///
/// NOTE (2026-11-12): the slug and the URL path are not always the same string.
/// `inventory-product-performance` is served at `/inventory/{cc}/product-performance`,
/// so matching on "/{slug}?" never fired and this endpoint was unreachable through the
/// guard — which is why the items pipeline had never collected anything. Each entry now
/// declares the path shape it accepts as well as its slug.
fn assert_allowed(url: &str) -> &'static str {
    // Exact slug-in-path match, for the four endpoints whose slug IS their path.
    for slug in ALLOWED {
        if url.contains(&format!("/{slug}?")) {
            return slug;
        }
    }
    // The one endpoint whose slug differs from its path: /inventory/{cc}/product-performance
    let path = url.split('?').next().unwrap_or("");
    if path.contains("/inventory/") && path.ends_with("/product-performance") {
        return "inventory-product-performance";
    }
    if url.ends_with("/health") {
        return "health";
    }
    panic!("ENDPOINT NOT ALLOWED by the five-endpoint rule: {url}");
}

/// Is this UPC a real product barcode, or a till placeholder?
/// Measured placeholders in the wild: "100", "238" (3 digits) — too short to identify
/// anything. A real UPC-A is 12 digits, EAN-13 is 13, GTIN-14 is 14; 8 covers EAN-8.
fn plausible_upc(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 8 || digits.len() > 14 {
        return None;
    }
    // A run of one repeated digit ("00000000") is a placeholder, not a barcode.
    if digits.chars().all(|c| c == digits.chars().next().unwrap()) {
        return None;
    }
    Some(digits)
}

/// Is this department a lottery product?
///
/// The department field is FREE TEXT, not a taxonomy: measured fleet-wide on 2026-11-12,
/// lottery appears as `LOTTERY`, `Lottery Instant`, `LOTTO`, `lottery`, `LOTTO INSTANT`,
/// `Scratch` and `Lotto Paid Out` — seven spellings. Matching only `== "LOTTERY"` let
/// instant-lottery tickets into the bestseller ranking (observed at ranks 3, 9 and 12).
///
/// `lott` is the safe stem: it catches every lottery spelling and cannot match a real
/// product department (no grocery, tobacco or fuel label contains it). `scratch` is
/// matched whole-word for the same reason the ledger needed it — bare `scratch` is how
/// one operator names their instant tickets.
fn is_lottery_dept(dept: &str) -> bool {
    let d = dept.trim().to_lowercase();
    if d.contains("lott") {
        return true;
    }
    d.split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "scratch" || w == "scartch" || w == "scratchoff")
}

/// Is this department something a store SELLS as a product?
///
/// The same table carries accounting rows with no product behind them — `Gift Card`,
/// `Loan Out`, `Bank Fees`, `Comcast Business (Telephone & Internet)`,
/// `Account Receviable`, `Check Cashing`, `Money Order`, `Store Supplies`. They have
/// `units_sold` and sort high, so without this they rank as bestsellers.
fn is_nonproduct_dept(dept: &str) -> bool {
    let d = dept.trim().to_lowercase();
    const NONPRODUCT: [&str; 22] = [
        "gift card",
        "giftcard",
        "loan out",
        "bank fee",
        "comcast",
        "account recev",
        "check cashing",
        "money order",
        "store supplies",
        "drive off",
        "paid out",
        "wca waste",
        "quadvest",
        "back office",
        "maintenance",
        "fuel & maint",
        "pnc bank",
        "first state bank",
        "yasmin impex",
        "propane",
        "inventory",
        "receviable",
    ];
    NONPRODUCT.iter().any(|k| d.contains(k))
}

/// Is this ROW lottery, regardless of department?
///
/// Measured 2026-11-12: instant tickets are coded to the wrong department at some
/// operators — `3-2-Won! Lottery $1`, `SUPER LOTTERIA` and `$50,$100,$500 Lottery $10`
/// all sit in `Wine`. Department alone misses them, and they ranked #8 in a trial run.
/// The description is the reliable signal, so both must be checked.
fn is_lottery(dept: &str, desc: &str) -> bool {
    if is_lottery_dept(dept) {
        return true;
    }
    let d = desc.trim().to_lowercase();
    d.contains("lott")
        || d.split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "scratch" || w == "scartch" || w == "scratchoff")
}

fn norm_desc(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for c in raw.trim().chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            prev_space = false;
            for l in c.to_lowercase() {
                out.push(l);
            }
        }
    }
    out
}

/// Identity for the cross-store ranking. See the header for why this is UPC-first.
///
/// The description fallback is DELIBERATELY CONSERVATIVE. Measured 2026-11-12: the label
/// "hp" carries 12 distinct UPCs, "wp" carries 5, "nof merchandise" carries 4 — these are
/// till categories, not products. A fallback that merges them produces exactly the false
/// ranking the owner rejected: "HP" ranked #1 across 4 stores in a trial run.
///
/// So a description only becomes an identity when it looks like a real product name:
/// at least 4 characters and at least 2 words, or a single word of 6+ characters that is
/// not a known placeholder. Anything shorter gets a per-store identity, which means it is
/// counted once and can never win a cross-store ranking on a false merge.
fn identity(desc: &str, dept: &str, upc: &str, store_key: &str) -> String {
    if let Some(u) = plausible_upc(upc) {
        return format!("upc:{u}");
    }
    let d = norm_desc(desc);
    let words: Vec<&str> = d.split(' ').filter(|w| !w.is_empty()).collect();
    let distinctive = (words.len() >= 2 && d.len() >= 4) || (words.len() == 1 && d.len() >= 6);
    if !distinctive {
        // Not identifiable across stores — scope it to the store AND keep the raw label,
        // so two different till categories in the same store never collapse into one.
        // (First attempt omitted the label and merged 7 unrelated "Novelty" rows into a
        // single entry that ranked #1 — the very failure this branch exists to prevent.)
        return format!("unk:{store_key}|{}|{}", norm_desc(dept), d);
    }
    format!("desc:{}|{}", norm_desc(dept), d)
}

struct Store {
    cc: String,
    sid: String,
    key: String,
}

#[derive(Default)]
struct Stats {
    requests: AtomicUsize,
    store_ok: AtomicUsize,
    store_err: AtomicUsize,
    store_empty: AtomicUsize,
    rows_seen: AtomicUsize,
    rows_kept: AtomicUsize,
    lottery_dropped: AtomicUsize,
    nonproduct_dropped: AtomicUsize,
    http_errors: AtomicUsize,
    /// Store keys that errored, in completion order. A bare count told nobody which
    /// stores failed, so the only way to retry was to re-run the whole fleet (2,546
    /// calls) and diff. Named, the list is actionable: pass it back as --stores.
    failed: std::sync::Mutex<Vec<String>>,
}

/// Self-test for the policy guard and the identity rule. Runs on every start: a guard that
/// silently stops matching is worse than no guard, because it reads as enforcement.
fn self_test() {
    let base = "https://iodfapi1n.modisoft.com";
    // product-performance: slug != path — this is the case that was broken.
    assert_eq!(
        assert_allowed(&format!("{base}/inventory/100740/product-performance?store_id=8")),
        "inventory-product-performance"
    );
    for slug in ["sales-by-week", "sales-by-department", "fuel-summary", "fuel-hourly-demand"] {
        assert_eq!(assert_allowed(&format!("{base}/{slug}?x=1")), slug);
    }
    // A denied endpoint must still panic. Verified by catching the unwind.
    for bad in [
        format!("{base}/top-movers?x=1"),
        format!("{base}/inventory/100740/replenishment?x=1"),
        format!("{base}/alerts/100740"),
        format!("{base}/gp-pulse/demand-forecast/100740/store-summary"),
    ] {
        let caught = std::panic::catch_unwind(|| assert_allowed(&bad)).is_err();
        assert!(caught, "guard FAILED to reject {bad}");
    }
    // Identity: placeholder UPCs must NOT be trusted as identity.
    assert!(plausible_upc("100").is_none(), "'100' is a till placeholder");
    assert!(plausible_upc("238").is_none(), "'238' is a till placeholder");
    assert!(plausible_upc("00000000").is_none(), "repeated digits are a placeholder");
    assert_eq!(plausible_upc("UPC 041570054432"), Some("041570054432".into()));
    assert_eq!(
        identity("Blue Bell", "Ice Cream", "100", "1:1"),
        identity("blue  bell", "ice  cream", "100", "1:1"),
        "description fallback must normalise case and whitespace"
    );
}

fn read_stores(path: &PathBuf) -> Result<Vec<Store>> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;

    // stores.json (the catalogue every other stage uses) is a JSON array of objects with
    // a "key" field. Accept it directly rather than requiring a derived text list: a
    // second list would drift from the catalogue, and the whole point of this stage is
    // that it ranks the same stores the rest of the pipeline reports.
    if text.trim_start().starts_with('[') {
        let arr: Vec<serde_json::Value> =
            serde_json::from_str(&text).with_context(|| format!("parse {} as JSON", path.display()))?;
        let mut out = Vec::with_capacity(arr.len());
        for v in arr {
            let key = v.get("key").and_then(|k| k.as_str()).unwrap_or("");
            let Some((cc, sid)) = key.split_once(':') else {
                continue; // a catalogue row without a usable key is skipped, not fatal
            };
            out.push(Store {
                key: format!("{cc}:{sid}"),
                cc: cc.trim().to_string(),
                sid: sid.trim().to_string(),
            });
        }
        if out.is_empty() {
            bail!("{} parsed as JSON but carried no usable store keys", path.display());
        }
        return Ok(out);
    }

    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // accepted forms: "cc:sid", "cc_sid" or "cc-sid" (stores_all.txt uses the last)
        let (cc, sid) = match line.split_once(':') {
            Some((a, b)) => (a, b),
            None => match line.split_once('_') {
                Some((a, b)) => (a, b),
                None => match line.rsplit_once('-') {
                    Some((a, b)) => (a, b),
                    None => bail!("bad store line: {line}"),
                },
            },
        };
        let (cc, sid) = (cc.trim().to_string(), sid.trim().to_string());
        if cc.is_empty() || sid.is_empty() {
            bail!("bad store line: {line}");
        }
        out.push(Store {
            key: format!("{cc}:{sid}"),
            cc,
            sid,
        });
    }
    Ok(out)
}

#[tokio::main]
async fn main() -> Result<()> {
    // --help must never trip the endpoint gate: the self-test deliberately panics on
    // denied endpoints, so running it before argument parsing made `collect-items
    // --help` print four panic traces and exit 0. Guard first, test second.
    let _args: Vec<String> = std::env::args().skip(1).collect();
    if _args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "collect-items — top N products per store, ranked across the fleet (five-endpoint rule)\n\n\
             USAGE:\n  collect-items --stores <path> --from YYYY-MM-DD --to YYYY-MM-DD [OPTIONS]\n\n\
             OPTIONS:\n\
             \x20 --stores <path>       text list (cc:sid / cc_sid / cc-sid) or stores.json\n\
             \x20 --from / --to        closed calendar window; pin both or the API's rolling\n\
             \x20                     90-day default makes successive runs non-independent\n\
             \x20 --top <n>            products kept per store (default 100)\n\
             \x20 --publish <n>        rows in the combined ranking (default 2000)\n\
             \x20 --concurrency <n>    requests in flight (default 16)\n\
             \x20 --out <path>         full per-store + combined output\n\
             \x20 --emit-sku <path>    page artifact for /items\n\
             \x20 --fleet-stores <n>   corpus store count for coverage (else --metrics DIR,\n\
             \x20                     else the input length, reported as unmeasured)\n\
             \x20 --metrics <dir>      count *.json here for the corpus denominator\n\
             \x20 --limit <n>          page size, max 500 (1000 returns 422)"
        );
        return Ok(());
    }
    self_test();
    let mut stores_path = PathBuf::from("stores_all.txt");
    let mut out_path = PathBuf::from("out/items/top100.json");
    let mut from = String::new();
    let mut to = String::new();
    let mut concurrency: usize = 16;
    let mut top_n: usize = 100;
    let mut publish_n: usize = 2000;
    let mut sku_path: Option<PathBuf> = None;
    let mut fleet_stores_arg: Option<u64> = None;
    let mut metrics_dir: Option<PathBuf> = None;
    let mut page_limit: usize = 500;
    let mut full = false;
    let mut base = "https://iodfapi1n.modisoft.com".to_string();
    let mut store_filter: Option<String> = None;
    let mut retry_from: Option<PathBuf> = None;
    let mut latest_snapshot = false;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--stores" => {
                stores_path = PathBuf::from(&args[i + 1]);
                i += 2
            }
            // Retry only the stores a previous run named in meta.failed_stores. Without this the
            // only recovery was re-running all 2,545 stores (~20 min) to re-attempt 17 of them.
            "--retry-failed" => {
                retry_from = Some(PathBuf::from(&args[i + 1]));
                i += 2
            }
            "--out" => {
                out_path = PathBuf::from(&args[i + 1]);
                i += 2
            }
            "--from" => {
                from = args[i + 1].clone();
                i += 2
            }
            "--to" => {
                to = args[i + 1].clone();
                i += 2
            }
            "--concurrency" => {
                concurrency = args[i + 1].parse()?;
                i += 2
            }
            "--fleet-stores" => {
                fleet_stores_arg = Some(args[i + 1].parse()?);
                i += 2;
            }
            "--metrics" => {
                metrics_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--emit-sku" => {
                sku_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--publish" => {
                publish_n = args[i + 1].parse()?;
                i += 2;
            }
            "--full" => {
                // Full catalogue: paginate until the store's `total` is exhausted instead
                // of taking one 500-row page. ~6,769 pages fleet-wide (~7 min/month) vs
                // 2,063 for the top-100 cut. Search needs the tail, ranking does not.
                full = true;
                i += 1;
            }
            "--top" => {
                top_n = args[i + 1].parse()?;
                i += 2
            }
            "--limit" => {
                page_limit = args[i + 1].parse()?;
                i += 2
            }
            "--base" => {
                base = args[i + 1].clone();
                i += 2
            }
            "--only" => {
                store_filter = Some(args[i + 1].clone());
                i += 2
            }
            "--latest-snapshot" => {
                latest_snapshot = true;
                i += 1
            }
            other => bail!("unknown argument: {other}"),
        }
    }

    // The window MUST be pinned. A rolling window differs per store, so a cross-store
    // ranking built on it would compare different periods and still look precise.
    //
    // --latest-snapshot is the one honest exception: it collects each store's LAST snapshot
    // and is only for stores that stopped reporting, where the alternative is no data at all.
    // It must never feed the fleet ranking, because every store's period differs. Worse, a
    // pinned window is echoed back verbatim in window_from/window_to, so pinning a wide range
    // to "include" stale data relabels months-old figures as current — measured on 86 stores,
    // all of which reported window_to=2026-10-31 for data actually ending in 2025.
    let window_valid = if latest_snapshot {
        true
    } else {
        NaiveDate::parse_from_str(&from, "%Y-%m-%d").is_ok()
            && NaiveDate::parse_from_str(&to, "%Y-%m-%d").is_ok()
    };
    if !window_valid {
        bail!("--from and --to (YYYY-MM-DD) are required unless --latest-snapshot is given");
    }
    if !latest_snapshot {
        let from_d = NaiveDate::parse_from_str(&from, "%Y-%m-%d")
            .context("--from YYYY-MM-DD is required and must be a valid date")?;
        let to_d = NaiveDate::parse_from_str(&to, "%Y-%m-%d")
            .context("--to YYYY-MM-DD is required and must be a valid date")?;
        if to_d < from_d {
            bail!("--to ({to}) is before --from ({from})");
        }
    }
    if page_limit > 500 {
        // 1000 returns HTTP 422 — the API's own ceiling, not a preference.
        bail!("--limit above 500 returns 422; 500 is the maximum");
    }
    if top_n == 0 || top_n > page_limit {
        bail!("--top must be between 1 and --limit ({page_limit})");
    }

    let mut stores = read_stores(&stores_path)?;
    if let Some(only) = &store_filter {
        stores.retain(|s| &s.key == only);
    }
    // --retry-failed narrows the catalogue to the keys a prior run explicitly reported as errored.
    // An empty or missing list must FAIL rather than quietly collect the whole fleet: a silent
    // widening here would re-spend every call while looking like a 17-store retry.
    if let Some(src) = &retry_from {
        let text = fs::read_to_string(src)
            .with_context(|| format!("read --retry-failed artifact {}", src.display()))?;
        let doc: Value = serde_json::from_str(&text)
            .with_context(|| format!("parse --retry-failed artifact {}", src.display()))?;
        let keys: Vec<String> = doc
            .get("meta")
            .and_then(|m| m.get("failed_stores"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        if keys.is_empty() {
            bail!("{} names no failed_stores; nothing to retry", src.display());
        }
        let before = stores.len();
        stores.retain(|s| keys.iter().any(|k| k == &s.key));
        eprintln!(
            "retrying {} of {} stores named in {}",
            stores.len(),
            before,
            src.display()
        );
        if stores.is_empty() {
            bail!("none of the named failed stores exist in the catalogue");
        }
    }
    if stores.is_empty() {
        bail!("no stores to collect");
    }

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (atlas-fetch; items tier1)")
        .timeout(StdDuration::from_secs(45))
        .pool_max_idle_per_host(concurrency * 2)
        .build()?;

    let sem = Arc::new(Semaphore::new(concurrency));
    let stats = Arc::new(Stats::default());
    let out = Arc::new(Mutex::new(Vec::<Value>::new()));
    let started = Instant::now();
    let total = stores.len();
    let done = Arc::new(AtomicUsize::new(0));
    let from_owned = from.clone();
    let to_owned = to.clone();
    let base_owned = base.clone();

    let results = stream::iter(stores.into_iter().map(|s| {
        let client = client.clone();
        let sem = sem.clone();
        let stats = stats.clone();
        let out = out.clone();
        let done = done.clone();
        let base = base_owned.clone();
        let (from, to) = (from_owned.clone(), to_owned.clone());
        async move {
            let _permit = sem.acquire().await.expect("semaphore");
            // --latest-snapshot sends no dates at all, so the API answers with each store's own
            // last snapshot and reports its true window_from/window_to.
            let date_q = if latest_snapshot {
                String::new()
            } else {
                format!("&date_from={from}&date_to={to}")
            };
            let url = |off: usize, lim: usize| format!(
                "{base}/inventory/{cc}/product-performance?store_id={sid}&client_code={cc}\
                 {date_q}&limit={lim}&offset={off}\
                 &sort=units_sold&order=desc&refresh=off",
                cc = s.cc,
                sid = s.sid,
                date_q = date_q,
                lim = lim,
                off = off
            );
            // Modisoft answers 500 on large pages for a subset of stores while serving the SAME
            // window fine at a smaller limit (measured: 16/16 stores failed at limit=500, all 16
            // returned 200 at limit=1, and limit=100/250 returned real rows). So a first-page 500
            // is treated as a page-size problem first and a store problem only after shrinking
            // to one row still fails — the old code blamed the store and dropped it.
            let mut lim = page_limit;
            // One 500-row page by default; with --full, walk pages until `total` is
            // covered. Kept as one loop so the single-page path costs exactly what it
            // did: same URL, same parse, same early exit.
            let mut kept: Vec<Value> = Vec::new();
            let mut dropped = 0usize;
            let mut nonproduct = 0usize;
            let mut total_catalogue: Value = Value::Null;
            let mut win_from: Value = Value::Null;
            let mut win_to: Value = Value::Null;
            let mut pages = 0usize;
            let mut got_any = false;

            loop {
                let offset = pages * lim;
                let u = url(offset, lim);
                assert_allowed(&u);
                stats.requests.fetch_add(1, Ordering::Relaxed);

                let mut attempt = 0u32;
                let mut status: Option<u16> = None;
                let body = loop {
                    match client.get(&u).send().await {
                        Ok(r) => {
                            status = Some(r.status().as_u16());
                            if r.status().is_success() {
                                break r.json::<Value>().await.ok();
                            }
                            break None;
                        }
                        Err(_) if attempt < 2 => {
                            attempt += 1;
                            tokio::time::sleep(StdDuration::from_millis(300 * attempt as u64)).await;
                        }
                        Err(_) => break None,
                    }
                };

                // First page only: a 500 that a smaller page can fix is not a dead store.
                // Halving is wrong — measured 500 and 250 fail while 100 succeeds, so a blind
                // halving staircase (500→250→125→62) steps OVER the good size and reports a live
                // store as dead. Try explicit known-good tiers instead, then give up.
                if body.is_none() && !got_any && status == Some(500) {
                    let next = if lim > 250 {
                        Some(250)
                    } else if lim > 100 {
                        Some(100)
                    } else if lim > 1 {
                        Some(1)
                    } else {
                        None
                    };
                    if let Some(n) = next {
                        lim = n;
                        continue;
                    }
                }
                if body.is_none() {
                    stats.http_errors.fetch_add(1, Ordering::Relaxed);
                }

                let doc = match body {
                    Some(d) => d,
                    None => {
                        // A first-page failure is a store error; a later-page failure
                        // keeps what was already collected rather than discarding it.
                        if !got_any {
                            stats.store_err.fetch_add(1, Ordering::Relaxed);
                            if let Ok(mut v) = stats.failed.lock() {
                                v.push(s.key.clone());
                            }
                            done.fetch_add(1, Ordering::Relaxed);
                            return;
                        }
                        break;
                    }
                };
                got_any = true;

                if total_catalogue.is_null() {
                    total_catalogue = doc.get("total").cloned().unwrap_or(Value::Null);
                    win_from = doc.get("window_from").cloned().unwrap_or(Value::Null);
                    win_to = doc.get("window_to").cloned().unwrap_or(Value::Null);
                }

                let items = doc.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if items.is_empty() {
                    break;
                }
                got_any = true;
                let page_len = items.len();
                stats.rows_seen.fetch_add(page_len, Ordering::Relaxed);

                // items arrive sorted by units_sold desc, so the first `top_n` survivors
                // are already the answer and no re-sort is needed.
                for it in items {
                    let dept = it.get("department_name").and_then(|v| v.as_str()).unwrap_or("");
                    let desc = it.get("item_description").and_then(|v| v.as_str()).unwrap_or("");
                    if is_lottery(dept, desc) {
                        dropped += 1;
                        continue;
                    }
                    if is_nonproduct_dept(dept) {
                        nonproduct += 1;
                        continue;
                    }
                    if !full && kept.len() >= top_n {
                        break;
                    }
                    let upc = it.get("upc").and_then(|v| v.as_str()).unwrap_or("");
                    let mut m = Map::new();
                    m.insert("desc".into(), json!(desc));
                    m.insert("dept".into(), json!(dept));
                    m.insert("upc".into(), json!(upc));
                    m.insert("id".into(), json!(identity(desc, dept, upc, &s.key)));
                    m.insert("units".into(), json!(it.get("units_sold").cloned().unwrap_or(Value::Null)));
                    m.insert("rank".into(), json!(it.get("rank_by_units").cloned().unwrap_or(Value::Null)));
                    m.insert("cls".into(), json!(it.get("mover_class").cloned().unwrap_or(Value::Null)));
                    kept.push(Value::Object(m));
                }

                pages += 1;
                if !full {
                    break;
                }
                let total_n = total_catalogue.as_u64().unwrap_or(0) as usize;
                // Stop when the server's own total is covered, or when a short page
                // proves there is nothing after it. Never loop past 100 pages: a store
                // that keeps returning full pages is a server fault, not 50,000 items.
                if offset + page_len >= total_n || page_len < page_limit || pages >= 100 {
                    break;
                }
            }

            if !got_any {
                stats.store_empty.fetch_add(1, Ordering::Relaxed);
                done.fetch_add(1, Ordering::Relaxed);
                return;
            }

            stats.lottery_dropped.fetch_add(dropped, Ordering::Relaxed);
            stats.nonproduct_dropped.fetch_add(nonproduct, Ordering::Relaxed);
            stats.rows_kept.fetch_add(kept.len(), Ordering::Relaxed);
            let rec = json!({
                "key": s.key,
                "cc": s.cc,
                "sid": s.sid,
                "total_catalogue": total_catalogue,
                "window_from": win_from,
                "window_to": win_to,
                "lottery_dropped": dropped,
                "items": kept,
            });
            out.lock().unwrap().push(rec);
            stats.store_ok.fetch_add(1, Ordering::Relaxed);
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 100 == 0 || n == total {
                eprintln!("[{n}/{total}] {:.1}s", started.elapsed().as_secs_f64());
            }
        }
    }))
    .buffer_unordered(concurrency)
    .collect::<Vec<_>>();
    results.await;

    let mut per_store = out.lock().unwrap().clone();
    per_store.sort_by(|a, b| {
        a.get("key").and_then(|v| v.as_str()).unwrap_or("")
            .cmp(b.get("key").and_then(|v| v.as_str()).unwrap_or(""))
    });

    // ---- combined ranking across stores -------------------------------------------
    // Counted, never summed: `stores` is how many stores kept this product in their
    // non-lottery top N, and `weighted` is the sum of (top_n - rank + 1) — a position
    // score that says "high in many stores" without pretending to be a quantity.
    struct Agg {
        desc: String,
        dept: String,
        upc: String,
        store_keys: std::collections::BTreeSet<String>,
        weighted: u64,
        best_rank: u64,
        median_unit: f64,
    }
    let mut agg: BTreeMap<String, Agg> = BTreeMap::new();
    for rec in &per_store {
        let rec_key = rec.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Some(items) = rec.get("items").and_then(|v| v.as_array()) else { continue };
        for (pos, it) in items.iter().enumerate() {
            let id = it.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let rank = it.get("rank").and_then(|v| v.as_u64()).unwrap_or(pos as u64 + 1);
            let weight = (top_n as u64).saturating_sub(pos as u64);
            let units = it.get("units").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let e = agg.entry(id.clone()).or_insert_with(|| Agg {
                desc: it.get("desc").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                dept: it.get("dept").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                upc: it
                    .get("upc")
                    .and_then(|v| v.as_str())
                    .and_then(plausible_upc)
                    .unwrap_or_default(),
                store_keys: std::collections::BTreeSet::new(),
                weighted: 0,
                best_rank: u64::MAX,
                median_unit: 0.0,
            });
            // Count DISTINCT stores. A store can carry the same label several times
            // (measured: store 192710:34 has 5 separate "HP" rows with 5 different
            // codes), so a row counter reported "4 stores" for one store's 5 rows.
            e.store_keys.insert(rec_key.clone());
            e.weighted += weight;
            e.best_rank = e.best_rank.min(rank);
            // mean of per-store units; a mean is not a fleet total, so it stays honest
            e.median_unit += units;
        }
    }
    let mut ranked: Vec<(String, Agg)> = agg.into_iter().collect();
    for (_, a) in ranked.iter_mut() {
        if !a.store_keys.is_empty() {
            a.median_unit /= a.store_keys.len() as f64;
        }
    }
    ranked.sort_by(|a, b| {
        b.1.store_keys
            .len()
            .cmp(&a.1.store_keys.len())
            .then(b.1.weighted.cmp(&a.1.weighted))
            .then(a.1.best_rank.cmp(&b.1.best_rank))
    });
    let combined: Vec<Value> = ranked
        .iter()
        .take(publish_n)
        .enumerate()
        .map(|(i, (id, a))| {
            json!({
                "rank": i + 1,
                "id": id,
                "desc": a.desc,
                "dept": a.dept,
                "upc": a.upc,
                "stores": a.store_keys.len(),
                "weighted": a.weighted,
                "best_rank": a.best_rank,
                "mean_units_per_store": (a.median_unit * 10.0).round() / 10.0,
            })
        })
        .collect();

    // ---- page artifact for /items ------------------------------------------------
    //
    // The live page is served from an artifact named sku.json whose shape was built
    // for a retired feed (per-item revenue and a recomputed change). This collector
    // publishes neither, so the artifact carries what it can actually support:
    // the ranked list, the store count behind it, and the coverage gap.
    //
    // Every field here is a measurement from this run, not a constant. The page
    // states `stores` of `fleet`; `gap` is the difference and is published so the
    // page never has to infer it, and never renders 100% coverage as if complete.
    if let Some(path) = sku_path.as_ref() {
        let page_rows: Vec<Value> = ranked
            .iter()
            .take(publish_n)
            .enumerate()
            .map(|(i, (id, a))| {
                json!({
                    "rank": i + 1,
                    "name": a.desc,
                    "upc": a.upc,
                    "stores": a.store_keys.len(),
                    "matched_by": if id.starts_with("upc:") { "upc" } else { "name" },
                })
            })
            .collect();

        // Counts the page prints. `single_store` is the honest tail: products that
        // appear at exactly one counter are not a fleet ranking, so the page can say
        // how much of the ranking is that.
        let single_store = ranked.iter().filter(|(_, a)| a.store_keys.len() == 1).count();
        let upc_rows = page_rows
            .iter()
            .filter(|r| r.get("matched_by").and_then(|v| v.as_str()) == Some("upc"))
            .count();
        let stored = stats.store_ok.load(Ordering::Relaxed);
        let gap = if total > stored { total - stored } else { 0 };

        let sku = json!({
            "anchor": to,
            "window_from": from,
            "window_to": to,
            "generated_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            "source_stores": stored,
            "fleet_stores": total,
            "gap_stores": gap,
            "distinct_products": ranked.len(),
            "single_store_products": single_store,
            "ranked_count": page_rows.len(),
            "upc_matched_rows": upc_rows,
            "lottery_dropped": stats.lottery_dropped.load(Ordering::Relaxed),
            "nonproduct_dropped": stats.nonproduct_dropped.load(Ordering::Relaxed),
            "lead": page_rows.first().cloned(),
            "rows": page_rows,
        });
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).ok();
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(&sku)?)?;
        fs::rename(&tmp, path)?;
    }

    // The honest denominator is the corpus (stores that have sales data at all), not the
    // length of the input list. Measured 2026-11-12: stores_all.txt carries 2,850 lines,
    // of which 342 have no metric file; publishing 2,850 made coverage read 72% when the
    // true figure against the corpus is 81%, and contradicted every other Atlas page,
    // which states 2,533 counters.
    // Denominator precedence, explicit and never silent:
    //   1. --fleet-stores N   (caller states the corpus count; the pipeline passes it)
    //   2. --metrics DIR      (count *.json in a corpus dir, for a local run)
    //   3. the input list     (last resort, and REPORTED so it can never masquerade
    //                          as a measured corpus count)
    // A previous version read a hardcoded server path with .unwrap_or(0) and fell back
    // to the list length when it did not exist, so a local run printed 72% coverage
    // when the truth was 81%. Silent fallbacks in a published figure are the defect.
    let corpus_stores = if let Some(n) = fleet_stores_arg {
        n as usize
    } else if let Some(dir) = metrics_dir.as_ref() {
        std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| {
                e.path().extension().map(|x| x == "json").unwrap_or(false)
            }).count())
            .unwrap_or(0)
    } else {
        0
    };
    let fleet_n = if corpus_stores > 0 { corpus_stores } else { total };
    let fleet_basis = if fleet_stores_arg.is_some() {
        "argument"
    } else if corpus_stores > 0 {
        "metrics dir"
    } else {
        "input list (corpus count NOT measured)"
    };

    let s = &stats;
    let doc = json!({
        "meta": {
            "generated_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            "window_from": from,
            "window_to": to,
            "tier": 1,
            "basis": format!("top {} non-lottery products per store by units_sold, one {}-row page each", top_n, page_limit),
            "identity": "UPC when plausible (8-14 digits), else normalised description + department",
            "published_n": publish_n,
            "published": "rankings and store counts only; no fleet revenue or units totals",
            "stores_requested": total,
            "corpus_stores": fleet_n,
            "fleet_stores_basis": fleet_basis,
            "stores_ok": s.store_ok.load(Ordering::Relaxed),
            "stores_empty": s.store_empty.load(Ordering::Relaxed),
            "stores_error": s.store_err.load(Ordering::Relaxed),
            // Named so a re-run needs only the failures: --stores <these keys>.
            "failed_stores": s.failed.lock().map(|v| v.clone()).unwrap_or_default(),
            "http_errors": s.http_errors.load(Ordering::Relaxed),
            "requests": s.requests.load(Ordering::Relaxed),
            "rows_seen": s.rows_seen.load(Ordering::Relaxed),
            "rows_kept": s.rows_kept.load(Ordering::Relaxed),
            "lottery_dropped": s.lottery_dropped.load(Ordering::Relaxed),
            "nonproduct_dropped": s.nonproduct_dropped.load(Ordering::Relaxed),
            "distinct_products": ranked.len(),
            "seconds": (started.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        },
        "combined": combined,
        "stores": per_store,
    });

    if let Some(dir) = out_path.parent() {
        fs::create_dir_all(dir).ok();
    }
    let tmp = out_path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(&doc)?)?;
    fs::rename(&tmp, &out_path)?;

    println!(
        "done {}",
        serde_json::to_string(&doc["meta"]).unwrap_or_default()
    );
    Ok(())
}
