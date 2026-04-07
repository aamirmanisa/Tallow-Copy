//! OpenStreetMap Overpass API importer (free fallback for Foursquare).
//!
//! Endpoint: <https://overpass-api.de/api/interpreter>
//! Query lang docs: <https://wiki.openstreetmap.org/wiki/Overpass_API>
//!
//! We pull `shop=supermarket` nodes either by bounding box or by `brand=*`
//! filter, then upsert into a local `osm_places` table.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection};
use serde::Deserialize;

use crate::models::ImportStats;

#[derive(Debug, Clone)]
pub struct OsmPlace {
    pub id: i64,
    pub name: String,
    pub brand: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub addr_street: Option<String>,
    pub addr_city: Option<String>,
    pub addr_postcode: Option<String>,
    pub opening_hours: Option<String>,
    pub tags: HashMap<String, String>,
}

pub struct OverpassImporter {
    pub db_path: PathBuf,
    pub endpoint: String,
}

impl OverpassImporter {
    pub fn new(db_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            endpoint: "https://overpass-api.de/api/interpreter".to_string(),
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }

    /// Build the Overpass QL query for a single bounding box.
    /// Public so it can be unit-tested without network.
    pub fn build_bbox_query(south: f64, west: f64, north: f64, east: f64) -> String {
        format!(
            "[out:json][timeout:90];node[\"shop\"=\"supermarket\"]({:.6},{:.6},{:.6},{:.6});out;",
            south, west, north, east
        )
    }

    pub fn build_brand_query(brand: &str) -> String {
        // Escape any embedded quotes; brand names rarely contain them.
        let brand = brand.replace('"', "\\\"");
        format!(
            "[out:json][timeout:90];node[\"shop\"=\"supermarket\"][\"brand\"=\"{}\"];out;",
            brand
        )
    }

    /// Split a bounding box into a grid of `cols x rows` sub-boxes.
    /// Useful when an entire state would exceed Overpass's per-query limits.
    pub fn chunk_bbox(
        south: f64,
        west: f64,
        north: f64,
        east: f64,
        cols: u32,
        rows: u32,
    ) -> Vec<(f64, f64, f64, f64)> {
        assert!(cols > 0 && rows > 0, "cols and rows must be > 0");
        assert!(north > south && east > west, "invalid bbox");
        let dx = (east - west) / cols as f64;
        let dy = (north - south) / rows as f64;
        let mut out = Vec::with_capacity((cols * rows) as usize);
        for r in 0..rows {
            for c in 0..cols {
                let s = south + dy * r as f64;
                let n = s + dy;
                let w = west + dx * c as f64;
                let e = w + dx;
                out.push((s, w, n, e));
            }
        }
        out
    }

    pub fn query_bbox(
        &self,
        south: f64,
        west: f64,
        north: f64,
        east: f64,
    ) -> Result<Vec<OsmPlace>> {
        let q = Self::build_bbox_query(south, west, north, east);
        self.execute(&q)
    }

    pub fn query_brand(&self, brand: &str) -> Result<Vec<OsmPlace>> {
        let q = Self::build_brand_query(brand);
        self.execute(&q)
    }

    fn execute(&self, query: &str) -> Result<Vec<OsmPlace>> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("hackthecart-import/0.1 (+https://hackthecart.local)")
            .timeout(Duration::from_secs(120))
            .build()?;
        let resp = client
            .post(&self.endpoint)
            .body(format!("data={}", urlencoding::encode(query)))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send()?;
        if !resp.status().is_success() {
            return Err(anyhow!("overpass http {}", resp.status()));
        }
        let parsed: OverpassResponse = resp.json()?;
        Ok(parsed.into_places())
    }

    /// Walk the continental US in a coarse grid and pull all supermarkets.
    pub fn import_us(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut conn = Connection::open(&self.db_path)?;
        Self::ensure_schema(&conn)?;
        let mut stats = ImportStats::default();
        // CONUS bbox roughly: south=24.5, west=-125, north=49.5, east=-66.9
        let chunks = Self::chunk_bbox(24.5, -125.0, 49.5, -66.9, 8, 5);
        for (s, w, n, e) in chunks {
            match self.query_bbox(s, w, n, e) {
                Ok(places) => {
                    let inserted = Self::upsert_places(&mut conn, &places)?;
                    stats.rows_read += places.len() as u64;
                    stats.rows_inserted += inserted;
                }
                Err(_) => stats.rows_failed += 1,
            }
        }
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }

    fn ensure_schema(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS osm_places (
                osm_id        INTEGER PRIMARY KEY,
                name          TEXT NOT NULL,
                brand         TEXT,
                lat           REAL NOT NULL,
                lng           REAL NOT NULL,
                addr_street   TEXT,
                addr_city     TEXT,
                addr_postcode TEXT,
                opening_hours TEXT,
                tags_json     TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_osm_places_brand ON osm_places(brand);",
        )?;
        Ok(())
    }

    fn upsert_places(conn: &mut Connection, places: &[OsmPlace]) -> Result<u64> {
        let tx = conn.transaction()?;
        let mut inserted = 0u64;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO osm_places
                    (osm_id, name, brand, lat, lng, addr_street, addr_city,
                     addr_postcode, opening_hours, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for p in places {
                let tags_json = serde_json::to_string(&p.tags).unwrap_or_else(|_| "{}".into());
                let n = stmt.execute(params![
                    p.id,
                    p.name,
                    p.brand,
                    p.lat,
                    p.lng,
                    p.addr_street,
                    p.addr_city,
                    p.addr_postcode,
                    p.opening_hours,
                    tags_json,
                ])?;
                inserted += n as u64;
            }
        }
        tx.commit()?;
        Ok(inserted)
    }
}

// ---------- Overpass JSON DTOs ----------

#[derive(Debug, Deserialize)]
struct OverpassResponse {
    #[serde(default)]
    elements: Vec<OverpassElement>,
}

#[derive(Debug, Deserialize)]
struct OverpassElement {
    #[serde(rename = "type")]
    _type: String,
    id: i64,
    #[serde(default)]
    lat: f64,
    #[serde(default)]
    lon: f64,
    #[serde(default)]
    tags: HashMap<String, String>,
}

impl OverpassResponse {
    fn into_places(self) -> Vec<OsmPlace> {
        self.elements
            .into_iter()
            .filter_map(|e| {
                let name = e.tags.get("name").cloned().unwrap_or_default();
                if name.is_empty() {
                    return None;
                }
                Some(OsmPlace {
                    id: e.id,
                    name,
                    brand: e.tags.get("brand").cloned(),
                    lat: e.lat,
                    lng: e.lon,
                    addr_street: e.tags.get("addr:street").cloned(),
                    addr_city: e.tags.get("addr:city").cloned(),
                    addr_postcode: e.tags.get("addr:postcode").cloned(),
                    opening_hours: e.tags.get("opening_hours").cloned(),
                    tags: e.tags,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbox_query_format() {
        let q = OverpassImporter::build_bbox_query(40.0, -74.0, 41.0, -73.0);
        assert!(q.contains("[out:json]"));
        assert!(q.contains("shop"));
        assert!(q.contains("supermarket"));
        assert!(q.contains("40.000000,-74.000000,41.000000,-73.000000"));
    }

    #[test]
    fn brand_query_escapes() {
        let q = OverpassImporter::build_brand_query("Trader Joe's");
        assert!(q.contains("brand"));
        assert!(q.contains("Trader Joe's"));
    }

    #[test]
    fn chunk_bbox_grid_size() {
        let chunks = OverpassImporter::chunk_bbox(0.0, 0.0, 10.0, 10.0, 2, 5);
        assert_eq!(chunks.len(), 10);
        // First chunk anchored at SW corner.
        let (s, w, n, e) = chunks[0];
        assert!((s - 0.0).abs() < 1e-9);
        assert!((w - 0.0).abs() < 1e-9);
        assert!((n - 2.0).abs() < 1e-9);
        assert!((e - 5.0).abs() < 1e-9);
        // Last chunk should reach NE corner.
        let (_, _, n, e) = chunks[chunks.len() - 1];
        assert!((n - 10.0).abs() < 1e-9);
        assert!((e - 10.0).abs() < 1e-9);
    }

    #[test]
    fn parses_overpass_json() {
        let body = r#"{
            "elements": [
                {"type":"node","id":1,"lat":40.7,"lon":-74.0,
                 "tags":{"name":"Test Mart","brand":"TestCo","shop":"supermarket"}},
                {"type":"node","id":2,"lat":0.0,"lon":0.0,
                 "tags":{"shop":"supermarket"}}
            ]
        }"#;
        let r: OverpassResponse = serde_json::from_str(body).unwrap();
        let places = r.into_places();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].name, "Test Mart");
        assert_eq!(places[0].brand.as_deref(), Some("TestCo"));
    }
}
