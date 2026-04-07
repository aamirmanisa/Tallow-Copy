//! Minimal SQLite schema bootstrap shared by all importers.
//!
//! All importers open this DB (path configurable via `HACKTHECART_DB` env or
//! `./hackthecart.db` default) and ensure tables exist before writing.

use anyhow::Result;
use rusqlite::Connection;
use std::path::PathBuf;

pub fn db_path() -> PathBuf {
    std::env::var("HACKTHECART_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("hackthecart.db"))
}

pub fn open() -> Result<Connection> {
    let conn = Connection::open(db_path())?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS stores (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            external_id TEXT UNIQUE,
            source TEXT NOT NULL,
            chain TEXT,
            banner TEXT,
            name TEXT NOT NULL,
            address TEXT,
            city TEXT,
            state TEXT,
            zip TEXT,
            lat REAL,
            lng REAL,
            phone TEXT,
            hours TEXT,
            accepts_snap INTEGER DEFAULT 0,
            accepts_wic INTEGER DEFAULT 0,
            accepts_ebt INTEGER DEFAULT 0,
            last_updated INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_stores_zip ON stores(zip);
        CREATE INDEX IF NOT EXISTS idx_stores_latlng ON stores(lat, lng);

        CREATE TABLE IF NOT EXISTS zip_demographics (
            zip TEXT PRIMARY KEY,
            population INTEGER,
            median_income_cents INTEGER,
            snap_enrollment_pct REAL,
            urban_classification TEXT,
            food_desert INTEGER,
            last_updated INTEGER
        );

        CREATE TABLE IF NOT EXISTS importer_checkpoint (
            importer TEXT PRIMARY KEY,
            last_row INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        "#,
    )?;
    Ok(())
}
