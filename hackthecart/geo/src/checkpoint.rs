//! Resume-from-checkpoint support for long importers.

use anyhow::Result;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn load(conn: &Connection, importer: &str) -> Result<u64> {
    let row: Option<i64> = conn
        .query_row(
            "SELECT last_row FROM importer_checkpoint WHERE importer = ?1",
            params![importer],
            |r| r.get(0),
        )
        .ok();
    Ok(row.unwrap_or(0) as u64)
}

pub fn save(conn: &Connection, importer: &str, last_row: u64) -> Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    conn.execute(
        "INSERT INTO importer_checkpoint(importer, last_row, updated_at)
         VALUES(?1, ?2, ?3)
         ON CONFLICT(importer) DO UPDATE SET last_row=excluded.last_row, updated_at=excluded.updated_at",
        params![importer, last_row as i64, now],
    )?;
    Ok(())
}
