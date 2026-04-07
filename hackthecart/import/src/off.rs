//! Open Food Facts JSONL importer.
//!
//! Streams the gzipped JSONL dump line-by-line, decodes each product, filters
//! by `countries_tags`, and stages rows in `off_products_raw` for the merger.

use crate::db;
use crate::models::off::{OffProduct, OffProductRaw};
use crate::models::ImportStats;
use anyhow::{Context, Result};
use flate2::read::MultiGzDecoder;
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::params;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::Instant;

const BATCH_SIZE: usize = 1000;

pub struct OffImporter {
    db_path: PathBuf,
    dump_path: PathBuf,
    countries_filter: Vec<String>,
}

impl OffImporter {
    pub fn new(db_path: impl AsRef<Path>, dump_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            dump_path: dump_path.as_ref().to_path_buf(),
            countries_filter: vec![],
        }
    }

    pub fn with_countries(mut self, countries: Vec<String>) -> Self {
        self.countries_filter = countries;
        self
    }

    /// Parse a quantity string like "500 g" or "12 fl oz" into (value, unit).
    pub fn parse_quantity(quantity: &str) -> Option<(f64, String)> {
        let q = quantity.trim();
        if q.is_empty() {
            return None;
        }
        let mut num = String::new();
        let mut rest = String::new();
        let mut seen_dot = false;
        for c in q.chars() {
            if rest.is_empty() && (c.is_ascii_digit() || (c == '.' && !seen_dot)) {
                if c == '.' {
                    seen_dot = true;
                }
                num.push(c);
            } else if !num.is_empty() {
                rest.push(c);
            }
        }
        let value: f64 = num.parse().ok()?;
        let unit = rest.trim().to_lowercase();
        if unit.is_empty() {
            return None;
        }
        Some((value, unit))
    }

    fn passes_country_filter(&self, p: &OffProduct) -> bool {
        if self.countries_filter.is_empty() {
            return true;
        }
        p.countries_tags
            .iter()
            .any(|t| self.countries_filter.iter().any(|f| t == f))
    }

    pub fn run(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut stats = ImportStats::default();

        let file = File::open(&self.dump_path)
            .with_context(|| format!("opening {}", self.dump_path.display()))?;
        let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);

        let pb = ProgressBar::new(file_size);
        pb.set_style(
            ProgressStyle::with_template(
                "{spinner} [{elapsed_precise}] [{bar:40}] {bytes}/{total_bytes} {msg}",
            )
            .unwrap()
            .progress_chars("=>-"),
        );

        let reader: Box<dyn Read> = if self
            .dump_path
            .extension()
            .map(|e| e == "gz")
            .unwrap_or(false)
        {
            Box::new(MultiGzDecoder::new(file))
        } else {
            Box::new(file)
        };
        let buf = BufReader::with_capacity(1 << 20, reader);

        let mut conn = db::open(&self.db_path)?;
        db::ensure_schema(&conn)?;

        let mut batch: Vec<OffProduct> = Vec::with_capacity(BATCH_SIZE);

        for (i, line) in buf.lines().enumerate() {
            stats.rows_read += 1;
            let line = match line {
                Ok(l) => l,
                Err(_) => {
                    stats.rows_failed += 1;
                    continue;
                }
            };
            if line.trim().is_empty() {
                continue;
            }
            let raw: OffProductRaw = match serde_json::from_str(&line) {
                Ok(r) => r,
                Err(_) => {
                    stats.rows_failed += 1;
                    continue;
                }
            };
            if raw.code.is_empty() {
                stats.rows_skipped += 1;
                continue;
            }
            let p: OffProduct = raw.into();
            if !self.passes_country_filter(&p) {
                stats.rows_skipped += 1;
                continue;
            }
            batch.push(p);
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
        batch: &[OffProduct],
        stats: &mut ImportStats,
    ) -> Result<()> {
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO off_products_raw
                 (code, product_name, brands, categories, quantity, size_value, size_unit,
                  countries_tags, image_url, ingredients_text, allergens, nutriscore_grade,
                  nova_group, nutriments_json)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )?;
            for p in batch {
                let (sv, su) = match p.quantity.as_deref().and_then(Self::parse_quantity) {
                    Some((v, u)) => (Some(v), Some(u)),
                    None => (None, None),
                };
                let countries = p.countries_tags.join(",");
                let nutriments = serde_json::to_string(&p.nutriments).unwrap_or_default();
                match stmt.execute(params![
                    p.code,
                    p.product_name,
                    p.brands,
                    p.categories,
                    p.quantity,
                    sv,
                    su,
                    countries,
                    p.image_url,
                    p.ingredients_text,
                    p.allergens,
                    p.nutriscore_grade,
                    p.nova_group,
                    nutriments,
                ]) {
                    Ok(_) => stats.rows_inserted += 1,
                    Err(_) => stats.rows_failed += 1,
                }
            }
        }
        tx.commit()?;
        Ok(())
    }
}
