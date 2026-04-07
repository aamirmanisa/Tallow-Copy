//! Import grocery stores from the Foursquare Open Source Places dump.
//!
//! Source: https://opensourceplaces.foursquare.com/
//!
//! The official dump ships as parquet partitioned by country. Parsing parquet
//! pulls in arrow + parquet which is heavy; for the launch we accept the
//! pre-converted CSV/NDJSON drop the data team produces from the parquet
//! (path passed via --input). Each line is a Foursquare place record.
//!
//! Filters: US only, category hierarchy under "Grocery Store",
//! "Supermarket", or "Warehouse Store".
//!
//! Idempotent — uses fsq_place_id as external_id with UPSERT semantics.
//! Resumable — checkpoint stores the last successfully processed row index.

use anyhow::{Context, Result};
use hackthecart_geo::{checkpoint, db};
use rusqlite::params;
use serde::Deserialize;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::time::{SystemTime, UNIX_EPOCH};

const IMPORTER: &str = "foursquare_places";

const GROCERY_CATEGORIES: &[&str] = &[
    "Grocery Store",
    "Supermarket",
    "Warehouse Store",
    "Wholesale Store",
];

#[derive(Debug, Deserialize)]
struct FsqPlace {
    fsq_place_id: String,
    name: Option<String>,
    #[serde(default)]
    categories: Vec<FsqCategory>,
    #[serde(default)]
    address: Option<String>,
    #[serde(default)]
    locality: Option<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    postcode: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    latitude: Option<f64>,
    #[serde(default)]
    longitude: Option<f64>,
    #[serde(default)]
    tel: Option<String>,
    #[serde(default)]
    hours: Option<String>,
    #[serde(default)]
    chains: Vec<FsqChain>,
}

#[derive(Debug, Deserialize)]
struct FsqCategory {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    plugin: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FsqChain {
    #[serde(default)]
    name: Option<String>,
}

fn is_grocery(p: &FsqPlace) -> bool {
    p.categories.iter().any(|c| {
        c.name
            .as_deref()
            .map(|n| GROCERY_CATEGORIES.iter().any(|g| n.contains(g)))
            .unwrap_or(false)
    })
}

fn main() -> Result<()> {
    let input = std::env::args()
        .nth(1)
        .context("usage: import_foursquare_places <path-to-ndjson>")?;
    let conn = db::open()?;
    let start = checkpoint::load(&conn, IMPORTER)?;
    println!("foursquare: resuming from row {start}");

    let f = File::open(&input).with_context(|| format!("open {input}"))?;
    let reader = BufReader::new(f);

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let mut imported = 0u64;
    let mut skipped = 0u64;

    for (idx, line) in reader.lines().enumerate() {
        let row = idx as u64;
        if row < start {
            continue;
        }
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let p: FsqPlace = match serde_json::from_str(&line) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("row {row}: parse error: {e}");
                continue;
            }
        };

        if p.country.as_deref() != Some("US") {
            skipped += 1;
        } else if !is_grocery(&p) {
            skipped += 1;
        } else {
            let chain = p.chains.first().and_then(|c| c.name.clone());
            conn.execute(
                "INSERT INTO stores
                    (external_id, source, chain, banner, name, address, city, state, zip,
                     lat, lng, phone, hours, last_updated)
                 VALUES (?1,'foursquare',?2,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(external_id) DO UPDATE SET
                    chain=excluded.chain, banner=excluded.banner, name=excluded.name,
                    address=excluded.address, city=excluded.city, state=excluded.state,
                    zip=excluded.zip, lat=excluded.lat, lng=excluded.lng,
                    phone=excluded.phone, hours=excluded.hours, last_updated=excluded.last_updated",
                params![
                    p.fsq_place_id,
                    chain,
                    p.name.unwrap_or_default(),
                    p.address,
                    p.locality,
                    p.region,
                    p.postcode,
                    p.latitude,
                    p.longitude,
                    p.tel,
                    p.hours,
                    now,
                ],
            )?;
            imported += 1;
        }

        if row % 5_000 == 0 && row > 0 {
            checkpoint::save(&conn, IMPORTER, row)?;
            println!("foursquare: row {row} imported={imported} skipped={skipped}");
        }
    }

    checkpoint::save(&conn, IMPORTER, u64::MAX)?;
    println!("foursquare: done. imported={imported} skipped={skipped}");
    Ok(())
}
