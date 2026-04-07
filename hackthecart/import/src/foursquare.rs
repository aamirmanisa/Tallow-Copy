//! Foursquare Open Source Places importer.
//!
//! Source: <https://opensourceplaces.foursquare.com/> (Apache 2.0, ~100M POIs).
//! Format: parquet snapshots described at
//! <https://docs.foursquare.com/data-products/docs/access-fsq-os-places>.
//!
//! This implementation focuses on the data model and the chain-name → store
//! banner matching. The actual parquet read is intentionally pluggable: we
//! expose `import_records` so callers can stream records from a parquet
//! reader, an NDJSON dump, or the Overpass fallback. A real parquet reader
//! is hidden behind a TODO so that this crate keeps a small dependency
//! surface until we wire in the `parquet` crate.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use rusqlite::{params, Connection};

use crate::models::ImportStats;

/// Grocery / supermarket category IDs in the FSQ taxonomy.
/// Reference: <https://docs.foursquare.com/data-products/docs/categories>
pub const GROCERY_CATEGORY_IDS: &[&str] = &[
    "17069", // Grocery Store
    "17070", // Supermarket
    "17071", // Warehouse / Wholesale store
    "17114", // Convenience Store (sometimes carries grocery)
];

#[derive(Debug, Clone)]
pub struct FsqPlace {
    pub fsq_place_id: String,
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub address: Option<String>,
    pub locality: String,
    pub region: String,
    pub postcode: String,
    pub country: String,
    pub fsq_category_ids: Vec<String>,
    pub fsq_category_labels: Vec<String>,
}

impl FsqPlace {
    /// Returns true if any of the place's categories indicate a grocery store.
    pub fn is_grocery(&self) -> bool {
        self.fsq_category_ids
            .iter()
            .any(|id| GROCERY_CATEGORY_IDS.contains(&id.as_str()))
    }
}

pub struct FoursquareImporter {
    pub db_path: PathBuf,
    pub parquet_path: PathBuf,
}

impl FoursquareImporter {
    pub fn new(db_path: impl AsRef<Path>, parquet_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            parquet_path: parquet_path.as_ref().to_path_buf(),
        }
    }

    /// Run the importer. Currently this is a thin orchestration shell — it
    /// opens the DB, ensures the destination table exists, then delegates
    /// row insertion to `import_records`. Wiring an actual parquet stream
    /// reader is left as a follow-up (see TODO below).
    pub fn run(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut conn = Connection::open(&self.db_path)?;
        Self::ensure_schema(&conn)?;

        // TODO: stream-read self.parquet_path with the `parquet` crate and
        // call `import_records` for each chunk. For now we report zero rows
        // when no parquet snapshot is materialized — callers should fall
        // back to `OverpassImporter` in that case.
        let mut stats = ImportStats::default();
        if !self.parquet_path.exists() {
            stats.duration_seconds = start.elapsed().as_secs_f64();
            return Ok(stats);
        }

        // Placeholder: an empty iterator until parquet wiring lands.
        let empty: Vec<FsqPlace> = Vec::new();
        stats = self.import_records(&mut conn, empty.into_iter())?;
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }

    /// Insert places into the local store table. Filters non-grocery rows.
    pub fn import_records<I>(&self, conn: &mut Connection, iter: I) -> Result<ImportStats>
    where
        I: Iterator<Item = FsqPlace>,
    {
        let tx = conn.transaction()?;
        let mut stats = ImportStats::default();
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO fsq_places
                    (fsq_place_id, name, latitude, longitude, address,
                     locality, region, postcode, country, banner_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for place in iter {
                stats.rows_read += 1;
                if !place.is_grocery() {
                    stats.rows_skipped += 1;
                    continue;
                }
                let banner_id = Self::match_to_banner(&place.name);
                let res = stmt.execute(params![
                    place.fsq_place_id,
                    place.name,
                    place.latitude,
                    place.longitude,
                    place.address,
                    place.locality,
                    place.region,
                    place.postcode,
                    place.country,
                    banner_id,
                ]);
                match res {
                    Ok(n) if n > 0 => stats.rows_inserted += 1,
                    Ok(_) => stats.rows_skipped += 1,
                    Err(_) => stats.rows_failed += 1,
                }
            }
        }
        tx.commit()?;
        Ok(stats)
    }

    fn ensure_schema(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS fsq_places (
                fsq_place_id TEXT PRIMARY KEY,
                name         TEXT NOT NULL,
                latitude     REAL NOT NULL,
                longitude    REAL NOT NULL,
                address      TEXT,
                locality     TEXT,
                region       TEXT,
                postcode     TEXT,
                country      TEXT,
                banner_id    INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_fsq_places_banner ON fsq_places(banner_id);
            CREATE INDEX IF NOT EXISTS idx_fsq_places_region ON fsq_places(region);",
        )?;
        Ok(())
    }

    /// Fuzzy chain-name → banner id. Pure function, easy to test.
    pub fn match_to_banner(name: &str) -> Option<i64> {
        let n = name.to_ascii_lowercase();
        // Hard-coded mapping for the major US chains. The real importer
        // resolves these against the `stores` banner table at runtime; for
        // now we use stable synthetic ids so tests can pin behavior.
        const CHAINS: &[(&str, i64)] = &[
            ("walmart", 1),
            ("kroger", 2),
            ("safeway", 3),
            ("albertsons", 4),
            ("publix", 5),
            ("aldi", 6),
            ("trader joe", 7),
            ("whole foods", 8),
            ("costco", 9),
            ("sam's club", 10),
            ("sams club", 10),
            ("target", 11),
            ("heb", 12),
            ("h-e-b", 12),
            ("meijer", 13),
            ("wegmans", 14),
            ("food lion", 15),
            ("giant", 16),
            ("stop & shop", 17),
        ];
        for (needle, id) in CHAINS {
            if n.contains(needle) {
                return Some(*id);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_chains() {
        assert_eq!(FoursquareImporter::match_to_banner("Walmart Supercenter #123"), Some(1));
        assert_eq!(FoursquareImporter::match_to_banner("KROGER 0042"), Some(2));
        assert_eq!(FoursquareImporter::match_to_banner("Trader Joe's"), Some(7));
        assert_eq!(FoursquareImporter::match_to_banner("H-E-B plus!"), Some(12));
        assert_eq!(FoursquareImporter::match_to_banner("Joe's Corner Deli"), None);
    }

    #[test]
    fn is_grocery_filters_categories() {
        let p = FsqPlace {
            fsq_place_id: "x".into(),
            name: "Anywhere".into(),
            latitude: 0.0,
            longitude: 0.0,
            address: None,
            locality: "".into(),
            region: "".into(),
            postcode: "".into(),
            country: "".into(),
            fsq_category_ids: vec!["17070".into()],
            fsq_category_labels: vec!["Supermarket".into()],
        };
        assert!(p.is_grocery());
        let p2 = FsqPlace {
            fsq_category_ids: vec!["99999".into()],
            ..p.clone()
        };
        assert!(!p2.is_grocery());
    }
}
