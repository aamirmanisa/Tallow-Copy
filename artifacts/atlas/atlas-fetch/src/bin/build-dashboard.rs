// build-dashboard — Rust port of /opt/txstore/build.py
//
// Aggregates data/metrics/*.json + data/stores.json into data/dashboard.json.
//
// PARITY CONTRACT: the JSON must match the Python output. Two things matter most:
//   1. key ORDER in each store row and in meta (serde_json Map preserves insertion order
//      only with the preserve_order feature; otherwise keys sort). The Python dict order is
//      the contract the frontend reads by name, so order is not required for correctness —
//      but the VALUES must be identical.
//   2. the GP outlier rule: a store's gross profit must sit within [-0.5*sales, 1.02*sales].
//      Outside that, sales are kept and GP is dropped, and the period is flagged in `sf`.
//      Getting this wrong silently changes every GP total on the site.
//
// The three derived guards are all reproduced: out-of-state exclusion, TX-centroid
// approximation, and the >14-day staleness flag.

use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate, Utc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const PERIODS: [&str; 5] = ["live", "yesterday", "last_week", "last_month", "ytd"];

// Lottery is a department row for ~22% of the estate's takings. The house rule is
// gross_ex_lottery = gross_total - lottery_sales, so every fleet-wide figure must net it
// out; lottery survives only in the per-store department list. Netted only when the
// period's own department rows reconcile to its own reported sales — if the payload
// contradicts itself, netting would invent a figure, so the slot stays None and the
// reader falls back to the inclusive total rather than a wrong net.
fn is_lottery_dept(name: &str) -> bool {
    let n = name.to_uppercase();
    // Deny-list first: these substrings contain a lottery-looking fragment but are not
    // lottery. SLOT is deliberately absent — "SLOT LOTTERY" is a real department name.
    if ["PILOT", "ALLOT", "BLOTTER", "PLOT", "PLOTTING"]
        .iter()
        .any(|d| n.contains(d))
    {
        return false;
    }
    [
        "LOT",        // lottery, lotto, lotery, lottry, loteria, loto, lotr, slot lottery
        "LOTT",
        "LOTERIA",    // dominant Texas spelling
        "LOTO",       // loto
        "LOTR",       // lotry
        "SCRATCH",    // scratch off / scratchers
        "SCRACH",     // upstream misspelling, common
        "INSTANT LOT",
        "ONLINE LOT",
    ]
    .iter()
    .any(|p| n.contains(p))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // Accept both `--data DIR` and the `--data=DIR` form; a silently unparsed flag looked
    // exactly like a successful run against production data (2026-11-08).
    let data_arg = args
        .iter()
        .position(|a| a == "--data")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--data=").map(|s| s.to_string()))
        });
    let data = PathBuf::from(data_arg.unwrap_or_else(|| "/opt/txstore/data".to_string()));
    let metrics_dir = data.join("metrics");
    let stores_path = data.join("stores.json");
    let out_path = arg(&args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| data.join("dashboard.json"));

    // ---- stores, minus national-crawl leakage --------------------------------
    let raw = fs::read_to_string(&stores_path).context("read stores.json")?;
    let all: Vec<Value> = serde_json::from_str(&raw).context("parse stores.json")?;

    // Owner ruling 2026-11-02: stores whose upstream gross profit is physically impossible
    // (|gp| > 1e9) are never collected again. Collection honours that list, so their metrics
    // can only ever be blank — publishing them as empty rows misrepresents them as stores
    // that reported nothing rather than stores we have deliberately stopped asking about.
    // They stay in stores.json (the catalogue is the record); they leave the published set.
    let excluded_path = arg(&args, "--collect-excluded")
        .unwrap_or_else(|| "/opt/txstore/excluded-stores.txt".to_string());
    let mut collect_excluded: std::collections::HashSet<String> = Default::default();
    if let Ok(txt) = fs::read_to_string(&excluded_path) {
        for line in txt.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            // The list uses cc_sid; payload keys use cc:sid.
            collect_excluded.insert(l.replace('_', ":"));
        }
    }

    let mut excluded = 0;
    let mut dropped_excluded = 0;
    let mut stores: Vec<Value> = Vec::new();
    for s in all {
        if s.get("out_of_state").and_then(|v| v.as_bool()) == Some(true) {
            excluded += 1;
        } else if s
            .get("key")
            .and_then(|v| v.as_str())
            .map(|k| collect_excluded.contains(k))
            .unwrap_or(false)
        {
            dropped_excluded += 1;
        } else {
            stores.push(s);
        }
    }
    if excluded > 0 {
        println!("excluded {excluded} out-of-state records");
    }
    if dropped_excluded > 0 {
        println!("dropped {dropped_excluded} collect-excluded records from the published payload");
    }

    // ---- metrics -------------------------------------------------------------
    let metrics = load_metrics(&metrics_dir)?;
    println!("metrics loaded: {}", metrics.len());

    // dept interning: name -> id, insertion-ordered
    let mut dept_ids: HashMap<String, usize> = HashMap::new();
    let mut dept_names: Vec<String> = Vec::new();
    let mut dept_counts: Vec<usize> = Vec::new();

    let mut totals: Vec<(f64, f64, usize, usize)> = vec![(0.0, 0.0, 0, 0); 5];
    // Fleet-wide ex-lottery takings per period, and a count so a partially-netted fleet is
    // visible rather than silently averaging over stores that could not be netted.
    let mut totals_ex: Vec<(f64, usize)> = vec![(0.0, 0); 5];
    // Sales from counters whose margin reconciles — the denominator behind the
    // published blended margin. See the gp exclusion note in the period loop.
    let mut totals_gp_sales: Vec<f64> = vec![0.0; 5];
    let mut anchors: Vec<String> = Vec::new();
    let mut weekly_fallback: usize = 0;
    let mut rows: Vec<Value> = Vec::new();

    // A store counts as trading when it carries metrics with a non-zero sale in
    // the current periods. The register's `closed` flag is no longer consulted
    // (owner, 2026-11-12: "don't use the closed and open concept anymore") —
    // it came from Cartzie's `IsStoreClosed` and was wrong in both directions
    // (measured 2026-11-11: 16 stores flagged closed were ringing sales through
    // the week ending 2026-11-08; 28 flagged open had not sold in months). If
    // data is coming through for a store, it is a store; that is the only status
    // we can source from data.
    let has_trade = |s: &Value| -> bool {
        let Some(k) = s.get("key").and_then(|v| v.as_str()) else {
            return false;
        };
        let Some(m) = metrics.get(k) else {
            return false;
        };
        let Some(periods) = m.get("periods").and_then(|p| p.as_object()) else {
            return false;
        };
        periods.values().any(|d| {
            d.get("sales")
                .and_then(|x| x.as_f64())
                .map(|v| v != 0.0)
                .unwrap_or(false)
        })
    };

    for s in &stores {
        let key = match s.get("key").and_then(|v| v.as_str()) {
            Some(k) => k.to_string(),
            None => continue,
        };
        let m = metrics.get(&key);

        let mut v: Vec<Value> = vec![Value::Null; 11];
        let mut sf: u32 = 0;
        let mut row_anchor: Value = Value::Null;

        if let Some(m) = m {
            // The published anchor is the last day the store actually traded, so a staleness
            // figure measures silence, not a rounding of the week boundary. `anchor_date` is
            // the START of the reported week (measured 2026-11-07: 2026-04-27 for a store
            // whose last week ended 2026-05-03), which made every lag on the site up to six
            // days pessimistic. Prefer the final `week_end` and fall back to anchor_date.
            //
            // A partial week is a window that has not closed yet: its `week_end` is in the
            // FUTURE and its `net_sales` is a running total. Including it published an anchor
            // ahead of the data — measured 2026-11-11, 2,419 of 2,533 stores carried a partial
            // W52 ending 2026-11-15 while the ledger's newest row was 2026-11-09, so the
            // homepage advertised a read six days newer than any figure it showed. Take the
            // newest CLOSED week; only fall back to a partial when it is the sole row.
            let closed_week_end = m
                .get("weekly")
                .and_then(|w| w.get("weeks"))
                .and_then(|w| w.as_array())
                .and_then(|weeks| {
                    weeks
                        .iter()
                        .filter(|w| !w.get("is_partial").and_then(|p| p.as_bool()).unwrap_or(false))
                        .filter_map(|w| w.get("week_end").and_then(|x| x.as_str()))
                        .filter(|d| !d.is_empty())
                        .max()
                        .map(|d| d.to_string())
                });
            let week_end = closed_week_end.or_else(|| {
                m.get("weekly")
                    .and_then(|w| w.get("weeks"))
                    .and_then(|w| w.as_array())
                    .and_then(|weeks| {
                        weeks
                            .iter()
                            .filter_map(|w| w.get("week_end").and_then(|x| x.as_str()))
                            .filter(|d| !d.is_empty())
                            .max()
                            .map(|d| d.to_string())
                    })
            });
            if let Some(a) = week_end.or_else(|| {
                m.get("anchor_date")
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
            }) {
                anchors.push(a.clone());
                row_anchor = json!(a);
            }
            let periods = m.get("periods").and_then(|p| p.as_object());
            for (i, p) in PERIODS.iter().enumerate() {
                let d = match periods.and_then(|o| o.get(*p)) {
                    Some(d) if d.is_object() => d,
                    _ => continue,
                };
                let sales = d.get("sales").and_then(|x| x.as_f64());
                let sales = match sales {
                    Some(sv) => sv,
                    None => continue,
                };
                let gp = d.get("gp").and_then(|x| x.as_f64());

                // Python:  suspect = gp is not None and sales not in (None, 0)
                //                      and not (-0.5*sales <= gp <= 1.02*sales)
                let suspect = match gp {
                    Some(g) if sales != 0.0 => !((-0.5 * sales) <= g && g <= (1.02 * sales)),
                    _ => false,
                };
                if suspect {
                    totals[i].3 += 1;
                    sf |= 1 << i;
                }
                v[2 * i] = json!(r2(sales));
                v[2 * i + 1] = if suspect {
                    Value::Null
                } else {
                    match gp {
                        Some(g) => json!(r2(g)),
                        None => Value::Null,
                    }
                };
                // Gross profit exclusion (owner decision, 2026-11-08): a counter whose
                // margin cannot exist is excluded from the blended margin WHOLE — its
                // sales leave the denominator too. Zeroing only the GP left a
                // denominator carrying revenue whose cost side is untrustworthy, so
                // the published margin was still wrong. `gp_sales` holds sales from
                // counters whose margin is usable; `sales` stays the true sales total
                // because the sales figures themselves are sound and are published
                // per counter unchanged. The builder's threshold is untouched
                // (GP outside [-0.5x, 1.02x] sales).
                totals[i].0 += sales;
                totals[i].1 += if suspect { 0.0 } else { gp.unwrap_or(0.0) };
                if !suspect {
                    totals_gp_sales[i] += sales;
                }
                totals[i].2 += 1;

                // ── ex-lottery netting for THIS period ──────────────────────
                // Derived from the period's own department rows, and only when those rows
                // add up to the period's own reported sales. If they disagree the payload
                // contradicts itself and netting would fabricate a figure, so v[10] stays
                // None and every reader falls back to the inclusive figure.
                let deps = d
                    .get("departments")
                    .and_then(|x| x.as_array())
                    .filter(|a| !a.is_empty());
                if let Some(deps) = deps {
                    let dsum: f64 = deps
                        .iter()
                        .map(|x| x.get("sales").and_then(|y| y.as_f64()).unwrap_or(0.0))
                        .sum();
                    if (dsum - sales).abs() <= 0.05 {
                        let lot: f64 = deps
                            .iter()
                            .filter(|x| {
                                is_lottery_dept(
                                    x.get("department").and_then(|y| y.as_str()).unwrap_or(""),
                                )
                            })
                            .map(|x| x.get("sales").and_then(|y| y.as_f64()).unwrap_or(0.0))
                            .sum();
                        v[10] = json!(r2(sales - lot));
                        totals_ex[i].0 += sales - lot;
                        totals_ex[i].1 += 1;
                    }
                }
            }
        }

        // ── weekly fallback ────────────────────────────────────────────────────
        // A store can carry a full 52-week series and still publish nothing, because the
        // period slots come only from `periods` and a store that stopped trading has none
        // recent enough (or none that survive the prior-year guard). The weekly series IS
        // its sales record: measured case 109300:44 — 43 weeks, $197,153.21 on disk, every
        // slot null. Publishing the sum keeps the store visible with its real takings and a
        // stale anchor, instead of blanking it as if it never reported.
        //
        // It lands in ytd (v[8]) because the series stops in the past and is not a
        // last-week figure. Only when ytd is absent, the series has non-zero sales, and the
        // store has no current reading at all — never overriding a real period figure.
        if let Some(m) = m {
            let wk = m
                .get("weekly")
                .and_then(|w| w.get("weeks"))
                .and_then(|w| w.as_array());
            if let Some(weeks) = wk {
                let wsum: f64 = weeks
                    .iter()
                    .map(|w| w.get("net_sales").and_then(|x| x.as_f64()).unwrap_or(0.0))
                    .sum();
                let has_current = !v[0].is_null() || !v[2].is_null();
                if v[8].is_null() && wsum != 0.0 && !has_current {
                    v[8] = json!(r2(wsum));
                    v[9] = Value::Null;
                    totals[4].0 += wsum;
                    totals[4].2 += 1;
                    weekly_fallback += 1;
                }
            }
        }

        // dept interning across every period this store carries
        let mut seen: Vec<usize> = Vec::new();
        if let Some(m) = m {
            if let Some(periods) = m.get("periods").and_then(|p| p.as_object()) {
                let mut seen_set: std::collections::HashSet<usize> = Default::default();
                for p in PERIODS.iter() {
                    let deps = periods
                        .get(*p)
                        .and_then(|d| d.get("departments"))
                        .and_then(|d| d.as_array());
                    if let Some(deps) = deps {
                        for dep in deps {
                            let raw_name =
                                dep.get("department").and_then(|x| x.as_str()).unwrap_or("");
                            let n = normalise_dept(raw_name);
                            if n.is_empty() {
                                continue;
                            }
                            let id = match dept_ids.get(&n) {
                                Some(id) => *id,
                                None => {
                                    let id = dept_names.len();
                                    dept_ids.insert(n.clone(), id);
                                    dept_names.push(n.clone());
                                    dept_counts.push(0);
                                    id
                                }
                            };
                            if seen_set.insert(id) {
                                dept_counts[id] += 1;
                            }
                        }
                    }
                }
                seen = seen_set.into_iter().collect();
            }
        }
        seen.sort();

        rows.push(json!({
            "key": key,
            "cc": s.get("cc").cloned().unwrap_or(Value::Null),
            "sid": s.get("sid").cloned().unwrap_or(Value::Null),
            "name": s.get("store_name").cloned().unwrap_or(Value::Null),
            "city": s.get("city").cloned().unwrap_or(Value::Null),
            "biz": s.get("biz").cloned().unwrap_or(Value::Null),
            "zip": s.get("zip").cloned().unwrap_or(Value::Null),
            "lat": s.get("lat").cloned().unwrap_or(Value::Null),
            "lon": s.get("lon").cloned().unwrap_or(Value::Null),
            "trading": has_trade(s),
            "anchor": row_anchor.clone(),
            "depts": seen,
            "v": v,
            "sf": sf,
        }));
    }

    anchors.sort();
    let mut anchor_max = anchors.last().cloned();

    // The per-store anchor is the newest CLOSED week end, which is a week boundary, not the
    // last day read: weeks end on Sunday, so on a Wednesday the newest one is three days old.
    // The card above the fold states "the day it was read", so publishing a week end there
    // understates what has been read by up to six days.
    //
    // The ledger is the other dated record we hold, and it carries a row per store-day. Take
    // whichever is later of (newest closed week end, newest ledger day). Both are real
    // observations with a date attached, so the later one is the honest answer to "when did
    // we last read". It is deliberately NOT today's date: if nothing has been collected, the
    // anchor must not advance.
    //
    // Guarded: a missing or unreadable ledger leaves the week-end anchor in place, because
    // failing to read it is not evidence that its date is wrong.
    let ledger_max = {
        let path = arg(&args, "--ledger")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/opt/atlas/state/daily_ledger.db"));
        if path.exists() {
            match rusqlite::Connection::open_with_flags(
                &path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ) {
                Ok(con) => con
                    .query_row("select max(date) from daily", [], |r| r.get::<_, Option<String>>(0))
                    .ok()
                    .flatten(),
                Err(_) => None,
            }
        } else {
            None
        }
    };
    if let Some(lm) = ledger_max {
        let later = match anchor_max.as_deref() {
            Some(a) => lm > a.to_string(),
            None => true,
        };
        if later {
            anchor_max = Some(lm);
        }
    }

    let anchor_max_dt = anchor_max
        .as_ref()
        .and_then(|a| NaiveDate::parse_from_str(a, "%Y-%m-%d").ok());

    // ---- the two coordinate/staleness guards ---------------------------------
    const TX_LAT: f64 = 31.968_599;
    const TX_LON: f64 = -99.901_813;
    let mut approx = 0;
    let mut stale = 0;

    for row in rows.iter_mut() {
        let lat = row.get("lat").and_then(|v| v.as_f64());
        let lon = row.get("lon").and_then(|v| v.as_f64());
        if let (Some(la), Some(lo)) = (lat, lon) {
            if (la - TX_LAT).abs() < 5e-4 && (lo - TX_LON).abs() < 5e-4 {
                row["approx"] = json!(true);
                approx += 1;
            }
        }
        if let (Some(amax), Some(a)) = (anchor_max_dt, row.get("anchor").and_then(|v| v.as_str())) {
            if let Ok(ad) = NaiveDate::parse_from_str(a, "%Y-%m-%d") {
                if (amax - ad).num_days() > 14 {
                    row["stale"] = json!(true);
                    stale += 1;
                }
            }
        }
    }

    let with_metrics = rows
        .iter()
        .filter(|r| {
            r.get("v")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().any(|x| !x.is_null()))
                .unwrap_or(false)
        })
        .count();
    // "open" is published as a count, so it must mean what the data says. See
    // `has_trade` above: trading is measured, never taken from the register flag.
    let open = stores.iter().filter(|s| has_trade(s)).count();

    let mut totals_obj = Map::new();
    for (i, p) in PERIODS.iter().enumerate() {
        totals_obj.insert(
            (*p).to_string(),
            json!({
                "sales": r2(totals[i].0),
                "gp": r2(totals[i].1),
                // Denominator for `gp`: sales from counters whose margin reconciles.
                // `sales` above still includes every counter — a bad margin does not
                // make the revenue wrong, only the cost side.
                "gp_sales": r2(totals_gp_sales[i]),
                "n": totals[i].2,
                "gp_outliers": totals[i].3,
                // Fleet takings with lottery netted out. n_ex_lottery counts only the
                // stores whose department rows reconciled, so a shortfall is visible
                // rather than averaged silently into the headline.
                "sales_ex_lottery": r2(totals_ex[i].0),
                "n_ex_lottery": totals_ex[i].1,
            }),
        );
    }

    let doc = json!({
        "meta": {
            "generated_at": Utc::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
            "anchor_max": anchor_max,
            "stale": stale,
            "approx_coords": approx,
            "mapped": stores.len(),
            "with_metrics": with_metrics,
            "open": open,
            "periods": PERIODS,
            "dept_names": dept_names,
            "dept_counts": dept_counts,
            "totals": Value::Object(totals_obj),
        },
        "stores": rows,
    });

    let tmp = out_path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(&doc)?)?;
    fs::rename(&tmp, &out_path)?;
    println!(
        "dashboard.json: {}/{} stores with metrics, anchor {:?}",
        with_metrics,
        stores.len(),
        doc["meta"]["anchor_max"]
    );
    if with_metrics == 0 {
        bail!("no store carried a metric — refusing to publish an empty dashboard");
    }
    Ok(())
}

fn load_metrics(dir: &PathBuf) -> Result<HashMap<String, Value>> {
    let mut out = HashMap::new();
    for e in fs::read_dir(dir).with_context(|| format!("read {}", dir.display()))? {
        let p = e?.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let txt = match fs::read_to_string(&p) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let v: Value = match serde_json::from_str(&txt) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if let Some(k) = v.get("key").and_then(|x| x.as_str()) {
            out.insert(k.to_string(), v);
        }
    }
    Ok(out)
}

/// Python: " ".join(s.split()).upper()
fn normalise_dept(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

// silence the unused import warning for Datelike on some toolchains
#[allow(dead_code)]
fn _touch(d: NaiveDate) -> i32 {
    d.year()
}
