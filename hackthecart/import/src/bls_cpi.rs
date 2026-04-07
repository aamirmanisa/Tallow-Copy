//! BLS CPI importer.
//!
//! API: <https://api.bls.gov/publicAPI/v2/timeseries/data/>
//! Free key registration: <https://data.bls.gov/registrationEngine/>
//!
//! We pull a curated set of food-at-home CPI series, parse the JSON, and
//! upsert into `cpi_observations`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::models::ImportStats;

#[derive(Debug, Clone)]
pub struct CpiDataPoint {
    pub year: i32,
    pub month: i32,
    pub value: f64,
    pub percent_change_1y: Option<f64>,
    pub percent_change_mom: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct CpiSeries {
    pub series_id: String,
    pub area: String,
    pub items: Vec<CpiDataPoint>,
}

pub struct BlsCpiImporter {
    pub db_path: PathBuf,
    pub api_key: Option<String>,
}

impl BlsCpiImporter {
    pub fn new(db_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            api_key: None,
        }
    }

    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// Curated food-at-home CPI series IDs.
    pub fn food_series() -> Vec<&'static str> {
        vec![
            "CUUR0000SAF11",  // Food at home
            "CUUR0000SAF112", // Meats, poultry, fish, eggs
            "CUUR0000SAF113", // Dairy and related
            "CUUR0000SAF114", // Fruits and vegetables
            "CUUR0000SAF115", // Nonalcoholic beverages
            "CUUR0000SAF116", // Other food at home
            "CUUR0000SEFV",   // Food away from home
        ]
    }

    pub fn fetch_series(
        &self,
        series_ids: &[&str],
        start_year: i32,
        end_year: i32,
    ) -> Result<Vec<CpiSeries>> {
        let body = BlsRequest {
            seriesid: series_ids.iter().map(|s| s.to_string()).collect(),
            startyear: start_year.to_string(),
            endyear: end_year.to_string(),
            registrationkey: self.api_key.clone(),
            calculations: Some(true),
        };
        let client = reqwest::blocking::Client::builder()
            .user_agent("hackthecart-import/0.1")
            .timeout(Duration::from_secs(60))
            .build()?;
        let resp = client
            .post("https://api.bls.gov/publicAPI/v2/timeseries/data/")
            .json(&body)
            .send()?;
        if !resp.status().is_success() {
            return Err(anyhow!("bls http {}", resp.status()));
        }
        let parsed: BlsResponse = resp.json()?;
        if parsed.status != "REQUEST_SUCCEEDED" {
            return Err(anyhow!("bls error: {} ({:?})", parsed.status, parsed.message));
        }
        Ok(parsed.into_series())
    }

    pub fn run(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut conn = Connection::open(&self.db_path)?;
        let series = self.fetch_series(&Self::food_series(), 2014, 2026)?;
        let mut stats = ImportStats::default();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO cpi_observations
                    (series_id, year, month, value, percent_change_1y, percent_change_mom)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for s in &series {
                for p in &s.items {
                    stats.rows_read += 1;
                    let n = stmt.execute(params![
                        s.series_id,
                        p.year,
                        p.month,
                        p.value,
                        p.percent_change_1y,
                        p.percent_change_mom,
                    ])?;
                    if n > 0 {
                        stats.rows_inserted += 1;
                    }
                }
            }
        }
        tx.commit()?;
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }
}

// ---------- BLS API DTOs ----------

#[derive(Debug, Serialize)]
struct BlsRequest {
    seriesid: Vec<String>,
    startyear: String,
    endyear: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    registrationkey: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    calculations: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct BlsResponse {
    status: String,
    #[serde(default)]
    message: Vec<String>,
    #[serde(rename = "Results")]
    results: BlsResults,
}

#[derive(Debug, Deserialize)]
struct BlsResults {
    #[serde(default)]
    series: Vec<BlsSeries>,
}

#[derive(Debug, Deserialize)]
struct BlsSeries {
    #[serde(rename = "seriesID")]
    series_id: String,
    #[serde(default)]
    data: Vec<BlsDatum>,
}

#[derive(Debug, Deserialize)]
struct BlsDatum {
    year: String,
    period: String, // "M01".."M13"
    value: String,
    #[serde(default)]
    calculations: Option<BlsCalculations>,
}

#[derive(Debug, Deserialize)]
struct BlsCalculations {
    #[serde(default)]
    pct_changes: Option<BlsPctChanges>,
}

#[derive(Debug, Deserialize)]
struct BlsPctChanges {
    #[serde(rename = "1")]
    one_month: Option<String>,
    #[serde(rename = "12")]
    twelve_months: Option<String>,
}

impl BlsResponse {
    fn into_series(self) -> Vec<CpiSeries> {
        self.results
            .series
            .into_iter()
            .map(|s| {
                let items: Vec<CpiDataPoint> = s
                    .data
                    .into_iter()
                    .filter_map(parse_datum)
                    .collect();
                CpiSeries {
                    series_id: s.series_id,
                    area: "US".into(),
                    items,
                }
            })
            .collect()
    }
}

fn parse_datum(d: BlsDatum) -> Option<CpiDataPoint> {
    let year: i32 = d.year.parse().ok()?;
    // BLS periods are "M01"..="M12" for monthly series. "M13" is annual avg.
    if !d.period.starts_with('M') {
        return None;
    }
    let month: i32 = d.period[1..].parse().ok()?;
    if month < 1 || month > 12 {
        return None;
    }
    let value: f64 = d.value.parse().ok()?;
    let (mom, yoy) = match d.calculations.and_then(|c| c.pct_changes) {
        Some(p) => (
            p.one_month.and_then(|s| s.parse::<f64>().ok()),
            p.twelve_months.and_then(|s| s.parse::<f64>().ok()),
        ),
        None => (None, None),
    };
    Some(CpiDataPoint {
        year,
        month,
        value,
        percent_change_1y: yoy,
        percent_change_mom: mom,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn food_series_includes_food_at_home() {
        let s = BlsCpiImporter::food_series();
        assert!(s.contains(&"CUUR0000SAF11"));
        assert!(s.len() >= 4);
    }

    #[test]
    fn parses_bls_monthly_response() {
        let body = r#"{
            "status": "REQUEST_SUCCEEDED",
            "message": [],
            "Results": {
                "series": [{
                    "seriesID": "CUUR0000SAF11",
                    "data": [
                        {"year":"2025","period":"M03","value":"312.4",
                         "calculations":{"pct_changes":{"1":"0.3","12":"2.1"}}},
                        {"year":"2025","period":"M13","value":"310.0"}
                    ]
                }]
            }
        }"#;
        let r: BlsResponse = serde_json::from_str(body).unwrap();
        let series = r.into_series();
        assert_eq!(series.len(), 1);
        // M13 (annual) should be filtered out.
        assert_eq!(series[0].items.len(), 1);
        let p = &series[0].items[0];
        assert_eq!(p.year, 2025);
        assert_eq!(p.month, 3);
        assert!((p.value - 312.4).abs() < 1e-6);
        assert_eq!(p.percent_change_mom, Some(0.3));
        assert_eq!(p.percent_change_1y, Some(2.1));
    }

    #[test]
    fn rejects_invalid_period() {
        let d = BlsDatum {
            year: "2025".into(),
            period: "Q01".into(),
            value: "100".into(),
            calculations: None,
        };
        assert!(parse_datum(d).is_none());
    }
}
