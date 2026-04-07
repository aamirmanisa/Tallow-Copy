//! Import BLS CPI food categories via the public API v2.
//!
//! No API key required (500 queries/day anonymous).
//! API: https://api.bls.gov/publicAPI/v2/timeseries/data/

use anyhow::{Context, Result};
use clap::Parser;
use hackthecart_importers::Database;
use serde::{Deserialize, Serialize};

const ENDPOINT: &str = "https://api.bls.gov/publicAPI/v2/timeseries/data/";

/// A handful of food-related CPI series.
const FOOD_SERIES: &[&str] = &[
    "CUUR0000SAF11", // Food at home
    "CUUR0000SAF112", // Meats, poultry, fish, eggs
    "CUUR0000SAF113", // Dairy
    "CUUR0000SAF114", // Fruits and vegetables
    "CUUR0000SAF12",  // Food away from home
];

#[derive(Parser, Debug)]
struct Args {
    #[arg(long, default_value = "postgres://localhost/hackthecart")]
    db: String,
    #[arg(long, default_value_t = 2020)]
    start_year: u32,
    #[arg(long, default_value_t = 2026)]
    end_year: u32,
    #[arg(long, default_value_t = false)]
    dry_run: bool,
}

#[derive(Serialize)]
struct BlsRequest<'a> {
    seriesid: &'a [&'a str],
    startyear: String,
    endyear: String,
}

#[derive(Debug, Deserialize)]
struct BlsResponse {
    #[serde(rename = "Results")]
    results: BlsResults,
}

#[derive(Debug, Deserialize)]
struct BlsResults {
    series: Vec<BlsSeries>,
}

#[derive(Debug, Deserialize)]
struct BlsSeries {
    #[serde(rename = "seriesID")]
    series_id: String,
    data: Vec<BlsDatum>,
}

#[derive(Debug, Deserialize)]
struct BlsDatum {
    year: String,
    period: String, // "M01".."M12"
    value: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let db = if args.dry_run {
        None
    } else {
        Some(Database::connect(&args.db).await.context("db connect")?)
    };

    if let Some(db) = &db {
        ensure_table(db).await?;
    }

    let client = reqwest::Client::new();
    let req = BlsRequest {
        seriesid: FOOD_SERIES,
        startyear: args.start_year.to_string(),
        endyear: args.end_year.to_string(),
    };

    let resp: BlsResponse = client
        .post(ENDPOINT)
        .json(&req)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut count = 0u64;
    for series in &resp.results.series {
        for d in &series.data {
            if !d.period.starts_with('M') {
                continue;
            }
            let month: u32 = d.period[1..].parse().unwrap_or(0);
            let year: i32 = d.year.parse().unwrap_or(0);
            let value: f64 = d.value.parse().unwrap_or(0.0);
            if year == 0 || month == 0 {
                continue;
            }

            if let Some(db) = &db {
                sqlx::query(
                    r#"
                    INSERT INTO cpi_trends (series_id, year, month, value)
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT (series_id, year, month) DO UPDATE SET value = EXCLUDED.value
                    "#,
                )
                .bind(&series.series_id)
                .bind(year)
                .bind(month as i32)
                .bind(value)
                .execute(&db.pool)
                .await?;
            }
            count += 1;
        }
    }

    println!("imported {count} CPI datapoints across {} series", resp.results.series.len());
    Ok(())
}

async fn ensure_table(db: &Database) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS cpi_trends (
            series_id TEXT NOT NULL,
            year      INTEGER NOT NULL,
            month     INTEGER NOT NULL,
            value     DOUBLE PRECISION NOT NULL,
            PRIMARY KEY (series_id, year, month)
        )
        "#,
    )
    .execute(&db.pool)
    .await?;
    Ok(())
}
