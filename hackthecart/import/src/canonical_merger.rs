//! Canonical merger: folds USDA + OFF staging tables into `canonical_products`.
//!
//! Strategy:
//! 1. Iterate USDA rows. For each, look for an OFF row with matching UPC.
//!    - If found: produce a merged record (USDA wins for nutrition/brand,
//!      OFF wins for image_url/categories).
//!    - Else: insert as USDA-only.
//! 2. Iterate OFF rows whose UPC was not consumed by step 1. Insert as OFF-only.
//! 3. Generate stable canonical_id = sha256(brand + name + size + unit)[..16].

use crate::db;
use crate::models::merged::{MergeStats, MergedProduct};
use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct CanonicalMerger {
    db_path: PathBuf,
}

impl CanonicalMerger {
    pub fn new(db_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
        }
    }

    /// Stable canonical ID. 16 hex chars of sha256 over normalized fields.
    pub fn canonical_id(brand: &str, name: &str, size: f64, unit: &str) -> String {
        let mut h = Sha256::new();
        h.update(normalize(brand).as_bytes());
        h.update(b"|");
        h.update(normalize(name).as_bytes());
        h.update(b"|");
        h.update(format!("{:.4}", size).as_bytes());
        h.update(b"|");
        h.update(normalize(unit).as_bytes());
        let out = h.finalize();
        hex16(&out)
    }

    pub fn merge(&self) -> Result<MergeStats> {
        let mut stats = MergeStats::default();
        let mut conn = db::open(&self.db_path)?;
        db::ensure_schema(&conn)?;

        let now = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        // Pass 1: USDA rows.
        let usda_rows: Vec<UsdaRow> = {
            let mut stmt = conn.prepare(
                "SELECT fdc_id, brand_owner, brand_name, gtin_upc, serving_size,
                        serving_size_unit, branded_food_category, ingredients
                 FROM usda_branded_raw",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(UsdaRow {
                    _fdc_id: r.get(0)?,
                    brand_owner: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    brand_name: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    gtin_upc: r.get(3)?,
                    serving_size: r.get(4)?,
                    serving_size_unit: r.get(5)?,
                    category: r.get(6)?,
                    ingredients: r.get(7)?,
                })
            })?;
            rows.filter_map(|r| r.ok()).collect()
        };

        let pb = ProgressBar::new(usda_rows.len() as u64);
        pb.set_style(
            ProgressStyle::with_template("{spinner} merging USDA [{bar:40}] {pos}/{len} {msg}")
                .unwrap()
                .progress_chars("=>-"),
        );

        let mut consumed_off_upcs: HashSet<String> = HashSet::new();

        let tx = conn.transaction()?;
        {
            let mut find_off = tx.prepare(
                "SELECT code, product_name, brands, categories, quantity, size_value,
                        size_unit, image_url, ingredients_text
                 FROM off_products_raw WHERE code = ?1",
            )?;
            let mut insert = tx.prepare(
                "INSERT INTO canonical_products
                 (upc, gtin, name, brand, manufacturer, category, size_value, size_unit,
                  pack_count, image_url, description, created_at, updated_at)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )?;

            for r in &usda_rows {
                let mut merged = MergedProduct::default();
                merged.brand = Some(if !r.brand_owner.is_empty() {
                    r.brand_owner.clone()
                } else {
                    r.brand_name.clone()
                });
                merged.manufacturer = Some(r.brand_owner.clone());
                merged.name = if !r.brand_name.is_empty() {
                    r.brand_name.clone()
                } else {
                    r.brand_owner.clone()
                };
                merged.upc = r.gtin_upc.clone();
                merged.gtin = r.gtin_upc.clone();
                merged.size_value = r.serving_size;
                merged.size_unit = r.serving_size_unit.clone();
                merged.category = r.category.clone();
                merged.description = r.ingredients.clone();

                if let Some(upc) = &r.gtin_upc {
                    if let Ok(off) = find_off.query_row(params![upc], |row| {
                        Ok(OffJoin {
                            _code: row.get::<_, String>(0)?,
                            product_name: row.get(1)?,
                            _brands: row.get(2)?,
                            categories: row.get(3)?,
                            _quantity: row.get::<_, Option<String>>(4)?,
                            size_value: row.get(5)?,
                            size_unit: row.get(6)?,
                            image_url: row.get(7)?,
                            ingredients_text: row.get(8)?,
                        })
                    }) {
                        // OFF wins for image and categories.
                        merged.image_url = off.image_url;
                        if merged.category.is_none() {
                            merged.category = off.categories;
                        }
                        if merged.size_value.is_none() {
                            merged.size_value = off.size_value;
                            merged.size_unit = off.size_unit;
                        }
                        if merged.description.is_none() {
                            merged.description = off.ingredients_text;
                        }
                        if let Some(n) = off.product_name {
                            if merged.name.is_empty() {
                                merged.name = n;
                            }
                        }
                        consumed_off_upcs.insert(upc.clone());
                        stats.merged += 1;
                    } else {
                        stats.usda_only += 1;
                    }
                } else {
                    stats.usda_only += 1;
                }

                if merged.name.trim().is_empty() {
                    continue;
                }
                merged.canonical_id = Self::canonical_id(
                    merged.brand.as_deref().unwrap_or(""),
                    &merged.name,
                    merged.size_value.unwrap_or(0.0),
                    merged.size_unit.as_deref().unwrap_or(""),
                );

                let _ = insert.execute(params![
                    merged.upc,
                    merged.gtin,
                    merged.name,
                    merged.brand,
                    merged.manufacturer,
                    merged.category,
                    merged.size_value,
                    merged.size_unit,
                    merged.pack_count,
                    merged.image_url,
                    merged.description,
                    now,
                    now,
                ]);
                pb.inc(1);
            }
        }
        tx.commit()?;
        pb.finish();

        // Pass 2: OFF orphans.
        let off_orphans: Vec<OffJoin> = {
            let mut stmt = conn.prepare(
                "SELECT code, product_name, brands, categories, quantity, size_value,
                        size_unit, image_url, ingredients_text FROM off_products_raw",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(OffJoin {
                    _code: row.get(0)?,
                    product_name: row.get(1)?,
                    _brands: row.get(2)?,
                    categories: row.get(3)?,
                    _quantity: row.get(4)?,
                    size_value: row.get(5)?,
                    size_unit: row.get(6)?,
                    image_url: row.get(7)?,
                    ingredients_text: row.get(8)?,
                })
            })?;
            rows.filter_map(|r| r.ok())
                .filter(|j| !consumed_off_upcs.contains(&j._code))
                .collect()
        };

        let pb = ProgressBar::new(off_orphans.len() as u64);
        pb.set_style(
            ProgressStyle::with_template("{spinner} merging OFF [{bar:40}] {pos}/{len}")
                .unwrap()
                .progress_chars("=>-"),
        );

        let tx = conn.transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO canonical_products
                 (upc, gtin, name, brand, manufacturer, category, size_value, size_unit,
                  pack_count, image_url, description, created_at, updated_at)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )?;
            for o in off_orphans {
                let name = o.product_name.clone().unwrap_or_default();
                if name.trim().is_empty() {
                    continue;
                }
                let brand = o._brands.clone();
                let _id = Self::canonical_id(
                    brand.as_deref().unwrap_or(""),
                    &name,
                    o.size_value.unwrap_or(0.0),
                    o.size_unit.as_deref().unwrap_or(""),
                );
                let _ = insert.execute(params![
                    Some(&o._code),
                    Some(&o._code),
                    name,
                    brand,
                    None::<String>,
                    o.categories,
                    o.size_value,
                    o.size_unit,
                    None::<i64>,
                    o.image_url,
                    o.ingredients_text,
                    now,
                    now,
                ]);
                stats.off_only += 1;
                pb.inc(1);
            }
        }
        tx.commit()?;
        pb.finish();

        Ok(stats)
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn hex16(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(16);
    for b in bytes.iter().take(8) {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

#[derive(Debug)]
struct UsdaRow {
    _fdc_id: i64,
    brand_owner: String,
    brand_name: String,
    gtin_upc: Option<String>,
    serving_size: Option<f64>,
    serving_size_unit: Option<String>,
    category: Option<String>,
    ingredients: Option<String>,
}

#[derive(Debug)]
struct OffJoin {
    _code: String,
    product_name: Option<String>,
    _brands: Option<String>,
    categories: Option<String>,
    _quantity: Option<String>,
    size_value: Option<f64>,
    size_unit: Option<String>,
    image_url: Option<String>,
    ingredients_text: Option<String>,
}
