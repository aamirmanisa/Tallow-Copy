//! SQLite connection helper and schema bootstrap.

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::Path;

/// Open a SQLite connection with sane pragmas for bulk import.
pub fn open(path: impl AsRef<Path>) -> Result<Connection> {
    let conn = Connection::open(path.as_ref())
        .with_context(|| format!("opening sqlite at {}", path.as_ref().display()))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "cache_size", -200_000)?; // ~200MB
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

/// Ensure the canonical_products table (and friends) exist.
/// Mirrors hackthecart/schema/001_canonical_product.sql.
pub fn ensure_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(include_str!("../../schema/001_canonical_product.sql"))
        .context("applying canonical product schema")?;

    // Staging tables for source-specific raw rows so the merger can join.
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS usda_branded_raw (
            fdc_id INTEGER PRIMARY KEY,
            brand_owner TEXT,
            brand_name TEXT,
            subbrand_name TEXT,
            gtin_upc TEXT,
            ingredients TEXT,
            serving_size REAL,
            serving_size_unit TEXT,
            household_serving TEXT,
            branded_food_category TEXT,
            data_source TEXT,
            modified_date TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_usda_upc ON usda_branded_raw(gtin_upc);

        CREATE TABLE IF NOT EXISTS off_products_raw (
            code TEXT PRIMARY KEY,
            product_name TEXT,
            brands TEXT,
            categories TEXT,
            quantity TEXT,
            size_value REAL,
            size_unit TEXT,
            countries_tags TEXT,
            image_url TEXT,
            ingredients_text TEXT,
            allergens TEXT,
            nutriscore_grade TEXT,
            nova_group INTEGER,
            nutriments_json TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_off_brands ON off_products_raw(brands);
        "#,
    )?;
    Ok(())
}
