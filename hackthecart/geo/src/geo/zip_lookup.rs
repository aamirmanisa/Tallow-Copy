//! ZIP -> lat/lng resolution via the US Census Geocoder (free, unlimited).
//!
//! Endpoint: https://geocoding.geo.census.gov/geocoder/locations/address
//!
//! Results are cached on disk as JSON keyed by ZIP for idempotent re-runs.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatLng {
    pub lat: f64,
    pub lng: f64,
}

/// Parse a US ZIP code, accepting "12345" or "12345-6789". Returns the 5-digit form.
pub fn parse_zip(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let core = trimmed.split('-').next()?.trim();
    if core.len() == 5 && core.chars().all(|c| c.is_ascii_digit()) {
        Some(core.to_string())
    } else {
        None
    }
}

pub struct ZipCache {
    path: PathBuf,
    map: HashMap<String, LatLng>,
}

impl ZipCache {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let map = if path.exists() {
            let raw = fs::read_to_string(&path)?;
            serde_json::from_str(&raw).unwrap_or_default()
        } else {
            HashMap::new()
        };
        Ok(Self { path, map })
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.path, serde_json::to_string_pretty(&self.map)?)?;
        Ok(())
    }

    pub fn get(&self, zip: &str) -> Option<&LatLng> {
        self.map.get(zip)
    }

    pub fn insert(&mut self, zip: String, ll: LatLng) {
        self.map.insert(zip, ll);
    }

    /// Look up a ZIP, hitting cache first; otherwise call the Census geocoder.
    pub fn lookup(&mut self, zip: &str) -> Result<LatLng> {
        let zip = parse_zip(zip).ok_or_else(|| anyhow!("invalid ZIP: {zip}"))?;
        if let Some(ll) = self.map.get(&zip) {
            return Ok(ll.clone());
        }
        let ll = census_geocode_zip(&zip)?;
        self.map.insert(zip.clone(), ll.clone());
        Ok(ll)
    }
}

/// Hit the US Census Geocoder for a ZIP centroid.
///
/// We use the address endpoint with `street=` empty and `zip=` set, which
/// returns the centroid of the ZIP Code Tabulation Area when matched.
pub fn census_geocode_zip(zip: &str) -> Result<LatLng> {
    let url = format!(
        "https://geocoding.geo.census.gov/geocoder/locations/address\
         ?street=&city=&state=&zip={zip}&benchmark=Public_AR_Current&format=json"
    );
    let body: serde_json::Value = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(15))
        .call()?
        .into_json()?;

    let matches = body
        .pointer("/result/addressMatches")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow!("no addressMatches in response"))?;

    let first = matches
        .first()
        .ok_or_else(|| anyhow!("no match for ZIP {zip}"))?;

    let coords = first
        .pointer("/coordinates")
        .ok_or_else(|| anyhow!("no coordinates field"))?;
    let lng = coords
        .get("x")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| anyhow!("missing x"))?;
    let lat = coords
        .get("y")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| anyhow!("missing y"))?;
    Ok(LatLng { lat, lng })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_zip() {
        assert_eq!(parse_zip("90210"), Some("90210".into()));
    }

    #[test]
    fn parse_zip_plus_four() {
        assert_eq!(parse_zip("90210-1234"), Some("90210".into()));
    }

    #[test]
    fn parse_zip_with_whitespace() {
        assert_eq!(parse_zip("  10001  "), Some("10001".into()));
    }

    #[test]
    fn rejects_short() {
        assert_eq!(parse_zip("123"), None);
    }

    #[test]
    fn rejects_alpha() {
        assert_eq!(parse_zip("ABCDE"), None);
    }

    #[test]
    fn cache_round_trip() {
        let dir = std::env::temp_dir().join("hackthecart-geo-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("cache.json");
        let mut c = ZipCache::load(&path).unwrap();
        c.insert("10001".into(), LatLng { lat: 40.75, lng: -73.99 });
        c.save().unwrap();
        let c2 = ZipCache::load(&path).unwrap();
        assert!(c2.get("10001").is_some());
    }
}
