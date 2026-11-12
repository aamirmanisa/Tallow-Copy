// json-peek — the small JSON reads refresh.sh used to do in Python.
//
// Three jobs, one binary, because they are all "read a JSON field and print it":
//
//   window   last `meta.window_to` month ("YYYY-MM"), or empty. Empty is the signal that
//            the artifact is unusable, so it must not be conflated with a real value.
//   stale    write the catalogue stores absent from full.json to the output path and print
//            how many. Prints "skip" when full.json is unreadable — the caller treats that
//            as "leave the existing stale set alone", which is different from "0 stale".
//   has      print 1 if `meta.window_to` starts with the given month, else 0.
//
// Replaces three `python3 -c` / heredoc calls in refresh.sh per the owner's rule that all
// data munging is Rust. Behaviour and exit codes match the Python they replace, including
// the "skip" token, so the shell logic around them needs no change other than the command.

use anyhow::{Context, Result};
use serde_json::Value;
use std::fs;
use std::path::Path;

fn read(path: &Path) -> Option<Value> {
    let s = fs::read_to_string(path).ok()?;
    serde_json::from_str(&s).ok()
}

/// `meta.window_to` truncated to YYYY-MM. Absent or malformed -> empty string.
fn window_to(v: &Value) -> String {
    v.get("meta")
        .and_then(|m| m.get("window_to"))
        .and_then(Value::as_str)
        .map(|s| s.chars().take(7).collect::<String>())
        .unwrap_or_default()
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("window") => {
            let p = a.get(1).context("window <path>")?;
            let w = read(Path::new(p)).map(|v| window_to(&v)).unwrap_or_default();
            println!("{w}");
        }
        Some("has") => {
            let p = a.get(1).context("has <path> <month>")?;
            let want = a.get(2).context("has <path> <month>")?;
            let got = read(Path::new(p)).map(|v| window_to(&v)).unwrap_or_default();
            println!("{}", if got == *want { 1 } else { 0 });
        }
        Some("stale") => {
            let cat_p = a.get(1).context("stale <catalogue> <full.json> <out>")?;
            let full_p = a.get(2).context("stale <catalogue> <full.json> <out>")?;
            let out_p = a.get(3).context("stale <catalogue> <full.json> <out>")?;

            // An unreadable catalogue is an empty catalogue in the Python original: print 0
            // and write an empty list, so a broken input never invents stores to fetch.
            let catalogue: Vec<Value> = read(Path::new(cat_p))
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();

            let full = match read(Path::new(full_p)) {
                Some(v) => v,
                None => {
                    // Distinct from "0 stale": no usable diff basis.
                    println!("skip");
                    return Ok(());
                }
            };

            let mut have: std::collections::HashSet<String> = std::collections::HashSet::new();
            for s in full.get("stores").and_then(Value::as_array).into_iter().flatten() {
                if let Some(k) = s.get("key").and_then(Value::as_str) {
                    have.insert(k.to_string());
                }
            }

            let missing: Vec<&Value> = catalogue
                .iter()
                .filter(|c| {
                    c.get("key")
                        .and_then(Value::as_str)
                        .map(|k| !have.contains(k))
                        .unwrap_or(false)
                })
                .collect();

            fs::write(out_p, serde_json::to_string(&missing)?)
                .with_context(|| format!("writing {out_p}"))?;
            println!("{}", missing.len());
        }
        _ => {
            eprintln!("usage: json-peek window <path> | has <path> <month> | stale <cat> <full> <out>");
            std::process::exit(2);
        }
    }
    Ok(())
}
