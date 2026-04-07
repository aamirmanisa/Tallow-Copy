//! USDA FoodData Central importer.
//!
//! Streams `branded_food.csv` from a downloaded FDC dump directory and inserts
//! rows into the `usda_branded_raw` staging table. The canonical merger then
//! folds these into `canonical_products`.

use crate::db;
use crate::models::usda::{UsdaBrandedFood, UsdaBrandedFoodCsv};
use crate::models::ImportStats;
use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::params;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Instant;

const BATCH_SIZE: usize = 1000;

pub struct UsdaImporter {
    db_path: PathBuf,
    dump_dir: PathBuf,
}

impl UsdaImporter {
    pub fn new(db_path: impl AsRef<Path>, dump_dir: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            dump_dir: dump_dir.as_ref().to_path_buf(),
        }
    }

    /// Stream-parse `branded_food.csv` and insert into `usda_branded_raw`.
    pub fn import_branded(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut stats = ImportStats::default();

        let path = self.dump_dir.join("branded_food.csv");
        let file = File::open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);

        let pb = ProgressBar::new(file_size);
        pb.set_style(
            ProgressStyle::with_template(
                "{spinner} [{elapsed_precise}] [{bar:40}] {bytes}/{total_bytes} ({bytes_per_sec}) {msg}",
            )
            .unwrap()
            .progress_chars("=>-"),
        );

        let mut rdr = csv::ReaderBuilder::new()
            .has_headers(true)
            .flexible(true)
            .from_reader(file);

        let mut conn = db::open(&self.db_path)?;
        db::ensure_schema(&conn)?;

        let mut batch: Vec<UsdaBrandedFood> = Vec::with_capacity(BATCH_SIZE);

        for (i, row) in rdr.deserialize::<UsdaBrandedFoodCsv>().enumerate() {
            stats.rows_read += 1;
            match row {
                Ok(r) => batch.push(r.into()),
                Err(_) => {
                    stats.rows_failed += 1;
                    continue;
                }
            }
            if batch.len() >= BATCH_SIZE {
                Self::flush_batch(&mut conn, &batch, &mut stats)?;
                batch.clear();
            }
            if i % 5000 == 0 {
                pb.set_message(format!("inserted {}", stats.rows_inserted));
            }
        }
        if !batch.is_empty() {
            Self::flush_batch(&mut conn, &batch, &mut stats)?;
        }
        pb.finish_with_message(format!("done: {} inserted", stats.rows_inserted));
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }

    fn flush_batch(
        conn: &mut rusqlite::Connection,
        batch: &[UsdaBrandedFood],
        stats: &mut ImportStats,
    ) -> Result<()> {
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO usda_branded_raw
                 (fdc_id, brand_owner, brand_name, subbrand_name, gtin_upc, ingredients,
                  serving_size, serving_size_unit, household_serving, branded_food_category,
                  data_source, modified_date)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
            )?;
            for r in batch {
                match stmt.execute(params![
                    r.fdc_id,
                    r.brand_owner,
                    r.brand_name,
                    r.subbrand_name,
                    r.gtin_upc,
                    r.ingredients,
                    r.serving_size,
                    r.serving_size_unit,
                    r.household_serving,
                    r.branded_food_category,
                    r.data_source,
                    r.modified_date,
                ]) {
                    Ok(_) => stats.rows_inserted += 1,
                    Err(_) => stats.rows_failed += 1,
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Placeholder for nutrition CSV import. Streams `food_nutrient.csv` if present.
    pub fn import_nutrition(&self) -> Result<ImportStats> {
        // Nutrition is intentionally minimal in v0: the canonical schema does not
        // store per-nutrient values yet, so we just count rows for reporting.
        let start = Instant::now();
        let mut stats = ImportStats::default();
        let path = self.dump_dir.join("food_nutrient.csv");
        if !path.exists() {
            return Ok(stats);
        }
        let file = File::open(&path)?;
        let mut rdr = csv::ReaderBuilder::new().has_headers(true).from_reader(file);
        for rec in rdr.records() {
            stats.rows_read += 1;
            if rec.is_err() {
                stats.rows_failed += 1;
            }
        }
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }

    /// Run the full USDA pipeline.
    pub fn run(&self) -> Result<ImportStats> {
        let mut s = self.import_branded()?;
        let n = self.import_nutrition()?;
        s.rows_read += n.rows_read;
        s.rows_failed += n.rows_failed;
        s.duration_seconds += n.duration_seconds;
        Ok(s)
    }
}
