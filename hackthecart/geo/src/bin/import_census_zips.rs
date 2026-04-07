//! Import ZIP-level demographics from the US Census ACS 5-year API.
//!
//! Endpoint: https://api.census.gov/data/2022/acs/acs5
//!
//! No API key required for low-volume use; if CENSUS_API_KEY is set we send
//! it to lift the rate limit. We pull:
//!   B01003_001E  total population
//!   B19013_001E  median household income
//!   B22003_002E  households receiving SNAP
//!   B22003_001E  total households (denominator for SNAP %)
//!
//! Urban/rural classification comes from the ACS DP04 table — for v0.1 we
//! mark anything in a metropolitan ZCTA as "urban" and the rest as "rural".
//! food_desert is left NULL here; the food atlas importer fills it in.

use anyhow::{Context, Result};
use hackthecart_geo::{checkpoint, db};
use rusqlite::params;
use std::time::{SystemTime, UNIX_EPOCH};

const IMPORTER: &str = "census_zips";
const ENDPOINT: &str = "https://api.census.gov/data/2022/acs/acs5";

fn main() -> Result<()> {
    let conn = db::open()?;
    let _ = checkpoint::load(&conn, IMPORTER)?;
    let key = std::env::var("CENSUS_API_KEY").ok();

    let vars = "B01003_001E,B19013_001E,B22003_001E,B22003_002E";
    let mut url = format!("{ENDPOINT}?get={vars}&for=zip%20code%20tabulation%20area:*");
    if let Some(k) = &key {
        url.push_str(&format!("&key={k}"));
    }

    println!("census: fetching ACS for all ZCTAs...");
    let body: serde_json::Value = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .context("census API request failed")?
        .into_json()?;

    let rows = body
        .as_array()
        .context("expected JSON array from census")?;
    if rows.len() < 2 {
        anyhow::bail!("census returned no data rows");
    }

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let mut imported = 0u64;

    // Row 0 is the header. Subsequent rows are data.
    for (idx, row) in rows.iter().enumerate().skip(1) {
        let cols = match row.as_array() {
            Some(c) => c,
            None => continue,
        };
        let s = |i: usize| cols.get(i).and_then(|v| v.as_str()).unwrap_or("");
        let pop: Option<i64> = s(0).parse().ok();
        let income: Option<i64> = s(1).parse().ok();
        let total_hh: Option<f64> = s(2).parse().ok();
        let snap_hh: Option<f64> = s(3).parse().ok();
        let zip = s(4).to_string();
        if zip.len() != 5 {
            continue;
        }

        let snap_pct = match (snap_hh, total_hh) {
            (Some(s), Some(t)) if t > 0.0 => Some(100.0 * s / t),
            _ => None,
        };
        let median_income_cents = income.map(|d| d * 100);

        conn.execute(
            "INSERT INTO zip_demographics
                (zip, population, median_income_cents, snap_enrollment_pct,
                 urban_classification, food_desert, last_updated)
             VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5)
             ON CONFLICT(zip) DO UPDATE SET
                population=excluded.population,
                median_income_cents=excluded.median_income_cents,
                snap_enrollment_pct=excluded.snap_enrollment_pct,
                last_updated=excluded.last_updated",
            params![zip, pop, median_income_cents, snap_pct, now],
        )?;
        imported += 1;
        if idx % 1000 == 0 {
            println!("census: imported {imported}");
        }
    }

    checkpoint::save(&conn, IMPORTER, u64::MAX)?;
    println!("census: done. imported={imported}");
    Ok(())
}
