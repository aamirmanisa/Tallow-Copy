use rusqlite::{params, Connection, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Open a SQLite connection with WAL mode and migrations applied.
pub fn open(db_path: &std::path::Path) -> SqliteResult<Connection> {
    let conn = Connection::open(db_path)?;

    // Enable WAL mode for concurrent reads during writes (SSE)
    conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    // Enforce foreign key constraints
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    // Retry for up to 5 seconds when locked (avoids busy errors)
    conn.execute_batch("PRAGMA busy_timeout=5000;")?;

    run_migrations(&conn)?;

    Ok(conn)
}

/// Run schema migrations: create tables and indexes if they don't exist.
fn run_migrations(conn: &Connection) -> SqliteResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS jobs (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'created',
            config_json TEXT NOT NULL,
            error_message TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS job_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            event TEXT NOT NULL,
            detail TEXT,
            timestamp TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_job_history_job_id ON job_history(job_id);
        CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status);
        CREATE INDEX IF NOT EXISTS idx_jobs_created_at ON jobs(created_at);",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub status: String,
    pub config_json: String,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JobHistoryEntry {
    pub id: i64,
    pub job_id: String,
    pub event: String,
    pub detail: Option<String>,
    pub timestamp: String,
}

// ---------------------------------------------------------------------------
// DAO functions
// ---------------------------------------------------------------------------

/// Create a new job. Returns the created Job.
pub fn create_job(conn: &Connection, name: &str, config_json: &str) -> SqliteResult<Job> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO jobs (id, name, status, config_json, created_at, updated_at) VALUES (?1, ?2, 'created', ?3, ?4, ?4)",
        params![id, name, config_json, now],
    )?;

    // Insert initial history event
    conn.execute(
        "INSERT INTO job_history (job_id, event, timestamp) VALUES (?1, 'created', ?2)",
        params![id, now],
    )?;

    Ok(Job {
        id,
        name: name.to_string(),
        status: "created".to_string(),
        config_json: config_json.to_string(),
        error_message: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

/// Get a single job by ID.
pub fn get_job(conn: &Connection, id: &str) -> SqliteResult<Option<Job>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, status, config_json, error_message, created_at, updated_at FROM jobs WHERE id = ?1",
    )?;
    let mut rows = stmt.query_map(params![id], |row| {
        Ok(Job {
            id: row.get(0)?,
            name: row.get(1)?,
            status: row.get(2)?,
            config_json: row.get(3)?,
            error_message: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    })?;
    match rows.next() {
        Some(Ok(job)) => Ok(Some(job)),
        Some(Err(e)) => Err(e),
        None => Ok(None),
    }
}

/// List all jobs, newest first. Optional status filter.
pub fn list_jobs(conn: &Connection, status_filter: Option<&str>) -> SqliteResult<Vec<Job>> {
    let jobs = if let Some(status) = status_filter {
        let mut stmt = conn.prepare(
            "SELECT id, name, status, config_json, error_message, created_at, updated_at FROM jobs WHERE status = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![status], |row| {
            Ok(Job {
                id: row.get(0)?,
                name: row.get(1)?,
                status: row.get(2)?,
                config_json: row.get(3)?,
                error_message: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        let mut vec = Vec::new();
        for row in rows {
            vec.push(row?);
        }
        vec
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, name, status, config_json, error_message, created_at, updated_at FROM jobs ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Job {
                id: row.get(0)?,
                name: row.get(1)?,
                status: row.get(2)?,
                config_json: row.get(3)?,
                error_message: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        let mut vec = Vec::new();
        for row in rows {
            vec.push(row?);
        }
        vec
    };
    Ok(jobs)
}

/// Update job status. Also inserts a history entry.
pub fn update_job_status(
    conn: &Connection,
    id: &str,
    new_status: &str,
    detail: Option<&str>,
) -> SqliteResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE jobs SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![new_status, now, id],
    )?;
    conn.execute(
        "INSERT INTO job_history (job_id, event, detail, timestamp) VALUES (?1, ?2, ?3, ?4)",
        params![id, new_status, detail, now],
    )?;
    Ok(())
}

/// Get audit trail for a job, ordered from oldest to newest.
pub fn get_job_history(conn: &Connection, job_id: &str) -> SqliteResult<Vec<JobHistoryEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, job_id, event, detail, timestamp FROM job_history WHERE job_id = ?1 ORDER BY id ASC",
    )?;
    let rows = stmt.query_map(params![job_id], |row| {
        Ok(JobHistoryEntry {
            id: row.get(0)?,
            job_id: row.get(1)?,
            event: row.get(2)?,
            detail: row.get(3)?,
            timestamp: row.get(4)?,
        })
    })?;
    let mut vec = Vec::new();
    for row in rows {
        vec.push(row?);
    }
    Ok(vec)
}
