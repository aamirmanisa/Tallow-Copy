//! Import USDA SNAP retailer flags.
//!
//! Source page: https://www.fns.usda.gov/snap/retailer-locator
//!
//! USDA publishes a periodic bulk CSV of authorized SNAP retailers (the
//! "Historical SNAP Retailer Locator Data" download). We accept its path via
//! the first CLI arg and update accepts_snap / accepts_wic / accepts_ebt on
//! existing stores using a name + 50m proximity match. Stores not present in
//! our table are inserted with source="snap" so subsequent FSQ/OSM passes can
//! enrich them.
//!
//! Idempotent — re-running just refreshes the flags.

use anyhow::{Context, Result};
use csv::ReaderBuilder;
use hackthecart_geo::geo::haversine;
use hackthecart_geo::{checkpoint, db};
use rusqlite::params;
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};

const IMPORTER: &str = "snap_retailers";

#[derive(Debug, Deserialize)]
struct SnapRow {
    #[serde(rename = "Store_Name", alias = "store_name")]
    name: String,
    #[serde(rename = "Street_Number", default)]
    street_number: Option<String>,
    #[serde(rename = "Street_Name", default)]
    street_name: Option<String>,
    #[serde(rename = "City", default)]
    city: Option<String>,
    #[serde(rename = "State", default)]
    state: Option<String>,
    #[serde(rename = "Zip5", default)]
    zip: Option<String>,
    #[serde(rename = "Latitude", default)]
    latitude: Option<f64>,
    #[serde(rename = "Longitude", default)]
    longitude: Option<f64>,
    #[serde(rename = "Authorization_Type", default)]
    auth_type: Option<String>,
}

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .context("usage: import_snap_retailers <csv-path>")?;
    let conn = db::open()?;
    let start = checkpoint::load(&conn, IMPORTER)?;
    println!("snap: resuming from row {start}");

    let mut rdr = ReaderBuilder::new().flexible(true).from_path(&path)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

    let mut updated = 0u64;
    let mut inserted = 0u64;

    for (idx, rec) in rdr.deserialize::<SnapRow>().enumerate() {
        let row = idx as u64;
        if row < start {
            continue;
        }
        let r = match rec {
            Ok(r) => r,
            Err(e) => {
                eprintln!("row {row}: {e}");
                continue;
            }
        };
        let (Some(lat), Some(lng)) = (r.latitude, r.longitude) else { continue };

        // SNAP authorization implies EBT acceptance. WIC isn't always implied; we
        // mark accepts_wic only when Authorization_Type contains "WIC".
        let wic = r.auth_type.as_deref().map(|s| s.contains("WIC")).unwrap_or(false);

        // Try to match an existing store within 50m + name match.
        let (min_lat, max_lat, min_lng, max_lng) = haversine::bounding_box(lat, lng, 0.05);
        let mut found_id: Option<i64> = None;
        {
            let mut stmt = conn.prepare(
                "SELECT id, name, lat, lng FROM stores
                 WHERE lat BETWEEN ?1 AND ?2 AND lng BETWEEN ?3 AND ?4",
            )?;
            let rows = stmt.query_map(params![min_lat, max_lat, min_lng, max_lng], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                    row.get::<_, f64>(3)?,
                ))
            })?;
            let target = r.name.to_lowercase();
            for row in rows {
                let (id, n, la, ln) = row?;
                if haversine::distance_meters(lat, lng, la, ln) <= 50.0 {
                    let nl = n.to_lowercase();
                    if nl.contains(&target) || target.contains(&nl) {
                        found_id = Some(id);
                        break;
                    }
                }
            }
        }

        if let Some(id) = found_id {
            conn.execute(
                "UPDATE stores SET accepts_snap=1, accepts_ebt=1,
                    accepts_wic = CASE WHEN ?1=1 THEN 1 ELSE accepts_wic END,
                    last_updated=?2 WHERE id=?3",
                params![wic as i64, now, id],
            )?;
            updated += 1;
        } else {
            let address = format!(
                "{} {}",
                r.street_number.unwrap_or_default(),
                r.street_name.unwrap_or_default()
            )
            .trim()
            .to_string();
            let ext = format!("snap:{}-{:.5},{:.5}", r.name, lat, lng);
            conn.execute(
                "INSERT INTO stores
                    (external_id, source, name, address, city, state, zip, lat, lng,
                     accepts_snap, accepts_wic, accepts_ebt, last_updated)
                 VALUES (?1,'snap',?2,?3,?4,?5,?6,?7,?8,1,?9,1,?10)
                 ON CONFLICT(external_id) DO UPDATE SET
                    accepts_snap=1, accepts_ebt=1, last_updated=excluded.last_updated",
                params![
                    ext, r.name, address, r.city, r.state, r.zip, lat, lng, wic as i64, now,
                ],
            )?;
            inserted += 1;
        }

        if row % 5000 == 0 && row > 0 {
            checkpoint::save(&conn, IMPORTER, row)?;
            println!("snap: row {row} updated={updated} inserted={inserted}");
        }
    }

    checkpoint::save(&conn, IMPORTER, u64::MAX)?;
    println!("snap: done. updated={updated} inserted={inserted}");
    Ok(())
}
