//! USDA Food Access Research Atlas importer.
//!
//! Source: https://www.ers.usda.gov/data-products/food-access-research-atlas/
//!
//! USDA publishes the atlas as an Excel workbook keyed by census tract
//! (CensusTract = 11-digit GEOID). For convenience we accept the
//! "Food Access Research Atlas" sheet exported as CSV (first CLI arg) and a
//! second CSV mapping tract -> ZCTA (HUD USPS Tract->ZIP crosswalk, free).
//!
//! Tract -> ZIP mapping uses the "TRACT,ZIP,RES_RATIO" columns of the HUD
//! crosswalk; we pick the ZIP with the highest residential ratio per tract.
//!
//! A ZIP is marked food_desert=1 if ANY of its associated tracts has the
//! `LILATracts_1And10` flag set (USDA's standard low-income / low-access
//! threshold).

use anyhow::{Context, Result};
use csv::ReaderBuilder;
use hackthecart_geo::{checkpoint, db};
use rusqlite::params;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

const IMPORTER: &str = "usda_food_atlas";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let atlas_csv = args
        .next()
        .context("usage: import_usda_food_atlas <atlas-csv> <hud-tract-zip-csv>")?;
    let crosswalk_csv = args.next().context("missing HUD crosswalk csv")?;

    let conn = db::open()?;
    let _ = checkpoint::load(&conn, IMPORTER)?;

    // 1. Build tract -> dominant ZIP map.
    println!("food_atlas: loading HUD crosswalk...");
    let mut tract_zip: HashMap<String, (String, f64)> = HashMap::new();
    let mut rdr = ReaderBuilder::new().flexible(true).from_path(&crosswalk_csv)?;
    let headers = rdr.headers()?.clone();
    let idx = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let i_tract = idx("TRACT").context("missing TRACT col")?;
    let i_zip = idx("ZIP").context("missing ZIP col")?;
    let i_ratio = idx("RES_RATIO").context("missing RES_RATIO col")?;

    for rec in rdr.records() {
        let r = match rec {
            Ok(r) => r,
            Err(_) => continue,
        };
        let tract = r.get(i_tract).unwrap_or("").to_string();
        let zip = r.get(i_zip).unwrap_or("").to_string();
        let ratio: f64 = r.get(i_ratio).unwrap_or("0").parse().unwrap_or(0.0);
        if tract.is_empty() || zip.len() != 5 {
            continue;
        }
        tract_zip
            .entry(tract)
            .and_modify(|cur| {
                if ratio > cur.1 {
                    *cur = (zip.clone(), ratio);
                }
            })
            .or_insert((zip, ratio));
    }
    println!("food_atlas: loaded {} tract->zip rows", tract_zip.len());

    // 2. Walk atlas, build set of food-desert ZIPs.
    println!("food_atlas: scanning atlas...");
    let mut rdr = ReaderBuilder::new().flexible(true).from_path(&atlas_csv)?;
    let headers = rdr.headers()?.clone();
    let i_tract = headers
        .iter()
        .position(|h| h.eq_ignore_ascii_case("CensusTract"))
        .context("missing CensusTract col")?;
    let i_lila = headers
        .iter()
        .position(|h| h.eq_ignore_ascii_case("LILATracts_1And10"))
        .context("missing LILATracts_1And10 col")?;

    let mut desert_zips: HashMap<String, bool> = HashMap::new();
    for rec in rdr.records() {
        let r = match rec {
            Ok(r) => r,
            Err(_) => continue,
        };
        let tract = r.get(i_tract).unwrap_or("");
        let lila: i32 = r.get(i_lila).unwrap_or("0").parse().unwrap_or(0);
        if let Some((zip, _)) = tract_zip.get(tract) {
            let entry = desert_zips.entry(zip.clone()).or_insert(false);
            if lila == 1 {
                *entry = true;
            }
        }
    }

    // 3. Update zip_demographics.
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let mut updated = 0u64;
    for (zip, is_desert) in &desert_zips {
        conn.execute(
            "INSERT INTO zip_demographics(zip, food_desert, last_updated)
             VALUES(?1, ?2, ?3)
             ON CONFLICT(zip) DO UPDATE SET
                food_desert=excluded.food_desert, last_updated=excluded.last_updated",
            params![zip, *is_desert as i64, now],
        )?;
        updated += 1;
    }

    checkpoint::save(&conn, IMPORTER, u64::MAX)?;
    println!("food_atlas: done. zips_updated={updated}");
    Ok(())
}
