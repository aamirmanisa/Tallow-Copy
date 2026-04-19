// TODO: implement page caching
use rusqlite::{Connection, Result};

pub fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS search_cache (
            query TEXT PRIMARY KEY,
            results TEXT NOT NULL,
            cached_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS page_cache (
            url TEXT PRIMARY KEY,
            body_hash TEXT NOT NULL,
            extracted TEXT,
            cached_at INTEGER NOT NULL
        );
    ")
}
