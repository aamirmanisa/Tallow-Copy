//! freshness — assert that the metric corpus is *current*, not merely present.
//!
//! Existence is a lie detector that never fires: `refresh.sh` counts `*.json`
//! files written in the last minute and calls it success. Measured on
//! production 2026-11-05, 2,485 of 2,485 files existed while 1,636 carried a
//! 2026-11-01 anchor, 122 carried 2026-11-03 and 463 were older than
//! 2026-11-02 — a file that has not been rewritten in four days still passes
//! an existence test, and the dashboard then publishes a stale anchor as if it
//! were today's.
//!
//! This is a gate, so it must be able to fail. Exit codes:
//!   0  every expected store is fresh enough
//!   1  at least one store is stale or missing
//!   2  the corpus could not be read at all (never a green light)
//!
//! "Fresh" means: the file's own anchor is >= `--min-anchor`, or — when the
//! file has no anchor field — its mtime is >= `--min-mtime`. Both checks are
//! reported separately, because a file rewritten today around yesterday's
//! numbers is exactly the failure mode this exists to catch.
//!
//! The store register's `closed` flag is NOT consulted (owner, 2026-11-12:
//! "don't use the closed and open concept anymore"). It comes from Cartzie's
//! `IsStoreClosed`, which is not a live status — measured 2026-11-11, 16 stores
//! flagged `closed` were ringing sales through the week ending 2026-11-08,
//! while 28 flagged open had not sold anything in months. Membership is decided
//! by whether data arrives, so a store counts in the denominator whenever it is
//! in `stores.json` or has a metric file on disk. What the flag used to hide —
//! stores that genuinely stopped reporting — is instead reported as `quiet`:
//! a non-fatal count with the cutoff date, so a dead store is visible as a dead
//! store rather than mislabelled as a freshness failure.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

struct Report {
    total: usize,
    fresh: usize,
    stale_anchor: usize,
    stale_mtime: usize,
    missing: usize,
    unreadable: usize,
    /// In the register or on disk, but no sale in the trailing window. Not a
    /// freshness failure: the store is not reporting. Counted and named so a
    /// dead store cannot pass as a current one.
    quiet: usize,
    /// Stale, but on the stopped-reporting list: the upstream feed is known to be gone, so
    /// this is expected rather than a collection failure. Counted and named, never merged
    /// into `quiet` (which means "no sale in the trailing window") and never added to the
    /// failure total.
    stopped: usize,
    oldest_anchor: Option<String>,
    anchor_histogram: BTreeMap<String, usize>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL freshness: {e:#}");
        std::process::exit(2);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "freshness — verify the metric corpus is current, not just present\n\n\
             USAGE:\n  freshness [OPTIONS]\n\n\
             OPTIONS:\n\
             \x20 --metrics <dir>     metric directory (default /opt/txstore/data/metrics)\n\
             \x20 --stores <path>     store catalogue (default /opt/txstore/data/stores.json)\n\
             \x20 --min-anchor <d>    oldest acceptable anchor, YYYY-MM-DD (default: yesterday UTC)\n\
             \x20 --max-age-hours <h> oldest acceptable mtime when no anchor exists (default 36)\n\
             \x20 --allow-stale <n>   tolerate this many stale stores (default 0)\n\
             \x20 --stopped <file>    cc_sid per line: feeds known to have stopped.\n\
             \x20                    Counted separately, never as a failure.\n\
             \x20 --json              machine-readable summary on stdout\n\
             \x20 --help, -h          print this and exit"
        );
        return Ok(());
    }

    let metrics = PathBuf::from(
        arg(&args, "--metrics").unwrap_or_else(|| "/opt/txstore/data/metrics".to_string()),
    );
    let stores_path =
        arg(&args, "--stores").unwrap_or_else(|| "/opt/txstore/data/stores.json".to_string());
    let allow_stale: usize = arg(&args, "--allow-stale")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // Stores whose upstream feed has demonstrably stopped, listed one cc_sid per line.
    //
    // Distinct from --allow-stale on purpose. A numeric tolerance hides ANY staleness below the
    // threshold, so a store that breaks tonight is invisible while the count stays under it. A
    // per-store list cannot do that: a store on the list is EXPECTED to be behind, and a store
    // that is not on the list still fails the gate. When a stopped store resumes reporting it
    // simply stops appearing here — no action needed.
    //
    // Measured 2026-11-28: 46 stores were at the modal anchor's edge, and six probed by hand
    // (999300_183, 119260_108, 848560_61, 218600_10, 185720_241, 192710_41) all returned an
    // anchor between 2026-11-02 and 2026-11-25 with count 0 — the feed is gone, not collection.
    // The floor stays the modal anchor, so a NEW failure still lands in `stale` and exits 1.
    let stopped_path = arg(&args, "--stopped");
    let stopped: std::collections::HashSet<String> = match &stopped_path {
        Some(p) => match fs::read_to_string(p) {
            Ok(raw) => raw
                .lines()
                .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
                .filter(|l| !l.is_empty())
                .map(|l| l.replace(':', "_"))
                .collect(),
            Err(_) => {
                // A missing list must not silently become "nothing is stopped": that would
                // fail every run on the known-dead feeds and look like a regression. Neither
                // may it become "skip the check". Say so and carry on with an empty set.
                eprintln!("NOTE: no stopped-reporting list at {p}; every stale store counts");
                std::collections::HashSet::new()
            }
        },
        None => std::collections::HashSet::new(),
    };
    let max_age_hours: u64 = arg(&args, "--max-age-hours")
        .and_then(|v| v.parse().ok())
        .unwrap_or(36);
    let json_out = args.iter().any(|a| a == "--json");

    // A store whose newest sale predates this date is counted `quiet`, not
    // `stale`. Default: 28 days before `--min-anchor` — wide enough that a store
    // closed at the end of last month is classified once, not re-litigated every
    // morning. `--silence-days 0` disables the distinction and makes every old
    // anchor stale again.
    let silence_days: u64 = arg(&args, "--silence-days")
        .and_then(|v| v.parse().ok())
        .unwrap_or(28);

    let min_anchor = match arg(&args, "--min-anchor") {
        Some(d) => d,
        None => yesterday_utc(),
    };
    if !is_iso_date(&min_anchor) {
        bail!("--min-anchor {min_anchor:?} is not YYYY-MM-DD");
    }
    let silence_cutoff: Option<String> = if silence_days == 0 {
        None
    } else {
        Some(days_before(&min_anchor, silence_days as i64))
    };

    // The store list is the denominator. Reading it first matters: without it a
    // gate can only measure the files that happen to exist, so a wiped corpus
    // reports "0 stale of 0" and goes green — the metric going dark exactly
    // when it goes clean.
    //
    // The denominator is the UNION of the register and the corpus. A store in
    // stores.json with no file is `missing`; a file on disk with no register row
    // is still a store we collect, so it counts too. Neither list alone is the
    // estate, and the `closed` flag is not consulted (see the module note).
    let raw = fs::read_to_string(&stores_path)
        .with_context(|| format!("read stores.json {stores_path}"))?;
    let arr: Vec<Value> = serde_json::from_str(&raw).context("parse stores.json")?;
    let mut expected: Vec<String> = Vec::new();
    let mut seen: BTreeMap<String, ()> = BTreeMap::new();
    for s in arr {
        let Some(cc) = s.get("cc").and_then(|v| v.as_str()) else {
            continue;
        };
        let sid = match s.get("sid") {
            Some(Value::String(v)) => v.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => continue,
        };
        let key = format!("{cc}_{sid}");
        if seen.insert(key.clone(), ()).is_none() {
            expected.push(key);
        }
    }
    for entry in fs::read_dir(&metrics)
        .with_context(|| format!("read metrics dir {}", metrics.display()))?
        .flatten()
    {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(key) = name.strip_suffix(".json") else {
            continue;
        };
        if seen.insert(key.to_string(), ()).is_none() {
            expected.push(key.to_string());
        }
    }
    if expected.is_empty() {
        bail!("stores.json and the metrics dir yielded 0 store keys — refusing to call an empty catalogue fresh");
    }

    let exclude = excluded_keys(&args);

    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(max_age_hours * 3600))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut r = Report {
        total: 0,
        fresh: 0,
        stale_anchor: 0,
        stale_mtime: 0,
        missing: 0,
        unreadable: 0,
        quiet: 0,
        stopped: 0,
        oldest_anchor: None,
        anchor_histogram: BTreeMap::new(),
    };
    let mut stale_keys: Vec<String> = Vec::new();
    let mut quiet_keys: Vec<String> = Vec::new();
    let mut stopped_keys: Vec<String> = Vec::new();

    for key in &expected {
        if exclude.contains(key) {
            continue;
        }
        r.total += 1;
        let path = metrics.join(format!("{key}.json"));

        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                r.missing += 1;
                stale_keys.push(key.clone());
                continue;
            }
        };

        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => {
                r.unreadable += 1;
                stale_keys.push(key.clone());
                continue;
            }
        };
        let doc: Value = match serde_json::from_str(&text) {
            Ok(d) => d,
            Err(_) => {
                r.unreadable += 1;
                stale_keys.push(key.clone());
                continue;
            }
        };

        let anchor = doc
            .get("anchor_date")
            .and_then(|v| v.as_str())
            .or_else(|| doc.get("anchor").and_then(|v| v.as_str()))
            .or_else(|| {
                doc.get("meta")
                    .and_then(|m| m.get("anchor"))
                    .and_then(|v| v.as_str())
            })
            .map(|s| s.to_string());

        match anchor {
            Some(a) => {
                *r.anchor_histogram.entry(a.clone()).or_insert(0) += 1;
                if r.oldest_anchor.as_ref().map(|o| a < *o).unwrap_or(true) {
                    r.oldest_anchor = Some(a.clone());
                }
                // ISO dates compare correctly as strings.
                if a.as_str() >= min_anchor.as_str() {
                    r.fresh += 1;
                } else if silence_cutoff
                    .as_deref()
                    .map(|c| last_sale(&doc).map(|l| l.as_str() < c).unwrap_or(true))
                    .unwrap_or(false)
                {
                    // Data is arriving; this store simply stopped selling. The
                    // collector cannot make a closed store trade, so this is not
                    // a freshness failure — but it is counted and listed.
                    r.quiet += 1;
                    quiet_keys.push(key.clone());
                } else {
                    if stopped.contains(key) {
                        // Known-dead upstream feed: expected, so it is not a freshness
                        // failure. Named in its own list so it stays visible.
                        r.stopped += 1;
                        stopped_keys.push(key.clone());
                    } else {
                        r.stale_anchor += 1;
                        stale_keys.push(key.clone());
                    }
                }
            }
            None => {
                // No anchor: fall back to mtime, and say so by counting it apart.
                // `stopped` is deliberately NOT honoured here: a dead upstream feed shows up
                // as an old anchor, so a store on the list that has no anchor at all is a
                // corrupt or missing local file, not a dead feed. Excusing it would hide a
                // real defect behind a list meant for something else.
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if mtime >= cutoff {
                    r.fresh += 1;
                } else {
                    r.stale_mtime += 1;
                    stale_keys.push(key.clone());
                }
            }
        }
    }

    if r.total == 0 {
        bail!("no stores to check after exclusions — refusing to report freshness");
    }

    let stale = r.stale_anchor + r.stale_mtime + r.missing + r.unreadable;

    if json_out {
        println!(
            "{}",
            serde_json::json!({
                "total": r.total,
                "fresh": r.fresh,
                "stale_anchor": r.stale_anchor,
                "stale_mtime": r.stale_mtime,
                "missing": r.missing,
                "unreadable": r.unreadable,
                "quiet": r.quiet,
                "silence_cutoff": silence_cutoff,
                "quiet_sample": quiet_keys.iter().take(20).collect::<Vec<_>>(),
                "stopped": r.stopped,
                "stopped_sample": stopped_keys.iter().take(20).collect::<Vec<_>>(),
                "stale_total": stale,
                "min_anchor": min_anchor,
                "max_age_hours": max_age_hours,
                "oldest_anchor": r.oldest_anchor,
                "anchor_histogram": r.anchor_histogram,
                "stale_sample": stale_keys.iter().take(20).collect::<Vec<_>>(),
                // Full set, not a sample: rebuilding stopped-stores.txt needs every key,
                // and the 20-item sample silently truncated the list to 44 of 46.
                "stale_keys": stale_keys.iter().collect::<Vec<_>>(),
                "stopped_keys": stopped_keys.iter().collect::<Vec<_>>(),
            })
        );
    } else {
        println!(
            "corpus {}: {} stores, {} fresh, {} stale (anchor {} / mtime {}), {} missing, {} unreadable, {} quiet (no sale since {}), {} stopped (upstream feed gone)",
            metrics.display(),
            r.total, r.fresh, stale, r.stale_anchor, r.stale_mtime, r.missing, r.unreadable,
            r.quiet,
            silence_cutoff.as_deref().unwrap_or("(disabled)"),
            r.stopped
        );
        println!(
            "min-anchor required: {min_anchor} (oldest seen: {:?})",
            r.oldest_anchor
        );
        for (anchor, n) in r.anchor_histogram.iter().rev().take(8) {
            println!("  anchor {anchor}: {n} stores");
        }
        if !stopped_keys.is_empty() {
            println!("stopped: {} known-dead feed(s)", stopped_keys.len());
            for k in stopped_keys.iter() {
                println!("  {k}");
            }
        }
        if !stale_keys.is_empty() {
            println!("stale sample ({} shown):", stale_keys.len().min(20));
            for k in stale_keys.iter().take(20) {
                println!("  {k}");
            }
        }
        if !quiet_keys.is_empty() {
            println!("quiet sample ({} shown of {}):", quiet_keys.len().min(20), quiet_keys.len());
            for k in quiet_keys.iter().take(20) {
                println!("  {k}");
            }
        }
    }

    if stale > allow_stale {
        eprintln!(
            "FAIL: {stale} of {} stores are not current (allow-stale={allow_stale})",
            r.total
        );
        std::process::exit(1);
    }
    Ok(())
}

fn excluded_keys(args: &[String]) -> Vec<String> {
    let path =
        arg(args, "--exclude").unwrap_or_else(|| "/opt/txstore/excluded-stores.txt".to_string());
    match fs::read_to_string(&path) {
        Ok(t) => t
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.replace(':', "_"))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..].iter().all(|c| c.is_ascii_digit())
}

/// Yesterday in UTC, derived from the system clock with civil-from-days
/// arithmetic so the gate needs no date crate.
fn yesterday_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    let days = if days == 0 { 0 } else { days - 1 };
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Newest `week_end` among weeks whose `net_sales` or `transaction_count` is
/// non-zero — the last date this store actually took money. `None` when the
/// store has never sold anything.
fn last_sale(doc: &Value) -> Option<String> {
    let weeks = doc.get("weekly")?.get("weeks")?.as_array()?;
    let mut newest: Option<String> = None;
    for w in weeks {
        let num = |k: &str| w.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let sold = num("net_sales") != 0.0 || num("sales") != 0.0 || num("transaction_count") != 0.0;
        if !sold {
            continue;
        }
        if let Some(end) = w.get("week_end").and_then(|v| v.as_str()) {
            if newest.as_deref().map(|n| end > n).unwrap_or(true) {
                newest = Some(end.to_string());
            }
        }
    }
    newest
}

/// Subtract `days` from an ISO date, via the same civil-day arithmetic the rest
/// of this file uses. Exact; no date crate.
fn days_before(iso: &str, days: i64) -> String {
    let parse = |s: &str, lo: usize, hi: usize| -> i64 { s[lo..hi].parse().unwrap_or(0) };
    let (y, m, d) = (parse(iso, 0, 4), parse(iso, 5, 7) as u32, parse(iso, 8, 10) as u32);
    let z = days_from_civil(y, m, d) - days;
    let (yy, mm, dd) = civil_from_days(z);
    format!("{yy:04}-{mm:02}-{dd:02}")
}

/// Howard Hinnant's days-from-civil. Exact for the whole range we need.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Howard Hinnant's days-from-civil inverse. Exact for the whole range we need.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[allow(dead_code)]
fn _assert_path(_p: &Path) {}
