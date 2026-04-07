//! Import grocery / convenience / wholesale stores from OSM via Overpass API.
//!
//! Rate limit: ~10K queries/day per IP. We issue ONE bulk query.
//!
//! Merge policy: Foursquare wins on metadata (name/chain/hours) when an OSM
//! node falls within 50m of an existing FSQ store with similar name. Otherwise
//! the OSM node is inserted as a new store row sourced from "osm".

use anyhow::{Context, Result};
use hackthecart_geo::geo::haversine;
use hackthecart_geo::{checkpoint, db};
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const IMPORTER: &str = "osm_overpass";
const OVERPASS: &str = "https://overpass-api.de/api/interpreter";

const QUERY: &str = r#"
[out:json][timeout:25];
area["ISO3166-1"="US"][admin_level=2]->.searchArea;
(
  node["shop"="supermarket"](area.searchArea);
  node["shop"="convenience"](area.searchArea);
  node["shop"="wholesale"](area.searchArea);
);
out body;
"#;

#[derive(Debug, Deserialize)]
struct OverpassResponse {
    elements: Vec<OverpassElement>,
}

#[derive(Debug, Deserialize)]
struct OverpassElement {
    id: i64,
    lat: Option<f64>,
    lon: Option<f64>,
    #[serde(default)]
    tags: std::collections::HashMap<String, String>,
}

fn name_match(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let (a, b) = (norm(a), norm(b));
    !a.is_empty() && (a == b || a.contains(&b) || b.contains(&a))
}

/// Find an existing store within 50m and matching name. Returns its row id.
fn find_nearby_match(conn: &Connection, lat: f64, lng: f64, name: &str) -> Result<Option<i64>> {
    let (min_lat, max_lat, min_lng, max_lng) = haversine::bounding_box(lat, lng, 0.05);
    let mut stmt = conn.prepare(
        "SELECT id, name, lat, lng FROM stores
         WHERE lat BETWEEN ?1 AND ?2 AND lng BETWEEN ?3 AND ?4",
    )?;
    let rows = stmt.query_map(params![min_lat, max_lat, min_lng, max_lng], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?))
    })?;
    for row in rows {
        let (id, n, la, ln) = row?;
        if haversine::distance_meters(lat, lng, la, ln) <= 50.0 && name_match(&n, name) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

fn main() -> Result<()> {
    let conn = db::open()?;
    let _ = checkpoint::load(&conn, IMPORTER)?;
    println!("osm: querying Overpass API...");

    let resp: OverpassResponse = ureq::post(OVERPASS)
        .timeout(Duration::from_secs(120))
        .send_form(&[("data", QUERY)])
        .context("overpass request failed")?
        .into_json()?;

    println!("osm: got {} elements", resp.elements.len());

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let mut inserted = 0u64;
    let mut merged = 0u64;

    for (idx, el) in resp.elements.iter().enumerate() {
        let (Some(lat), Some(lng)) = (el.lat, el.lon) else { continue };
        let name = el.tags.get("name").cloned().unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let address = el.tags.get("addr:street").cloned();
        let city = el.tags.get("addr:city").cloned();
        let state = el.tags.get("addr:state").cloned();
        let zip = el.tags.get("addr:postcode").cloned();
        let phone = el.tags.get("phone").cloned();
        let hours = el.tags.get("opening_hours").cloned();
        let brand = el.tags.get("brand").cloned();

        if let Some(existing_id) = find_nearby_match(&conn, lat, lng, &name)? {
            // FSQ wins on metadata; only fill missing geometry & opening_hours.
            conn.execute(
                "UPDATE stores SET
                    lat = COALESCE(lat, ?1),
                    lng = COALESCE(lng, ?2),
                    hours = COALESCE(hours, ?3),
                    last_updated = ?4
                 WHERE id = ?5",
                params![lat, lng, hours, now, existing_id],
            )?;
            merged += 1;
        } else {
            let ext = format!("osm:{}", el.id);
            conn.execute(
                "INSERT INTO stores
                    (external_id, source, chain, banner, name, address, city, state, zip,
                     lat, lng, phone, hours, last_updated)
                 VALUES (?1,'osm',?2,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(external_id) DO UPDATE SET
                    name=excluded.name, lat=excluded.lat, lng=excluded.lng,
                    last_updated=excluded.last_updated",
                params![
                    ext, brand, name, address, city, state, zip, lat, lng, phone, hours, now,
                ],
            )?;
            inserted += 1;
        }

        if idx % 1000 == 0 && idx > 0 {
            println!("osm: processed {idx} inserted={inserted} merged={merged}");
        }
    }

    checkpoint::save(&conn, IMPORTER, u64::MAX)?;
    println!("osm: done. inserted={inserted} merged={merged}");
    Ok(())
}
