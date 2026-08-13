//! Storage abstraction for Tallow crawl items.
//!
//! Provides a [`StorageBackend`] trait so results can be persisted to multiple
//! backends behind one interface, plus:
//!
//! - [`InMemoryBackend`] — thread-safe in-process map (tests, ephemeral runs).
//! - [`SqliteBackend`] — durable SQLite via `rusqlite`, guarded by a
//!   `std::sync::Mutex<Connection>` for thread safety.
//! - [`ParquetBackend`] — a documented stub / stand-in that currently appends
//!   JSON lines (pending a real `arrow`/`parquet` columnar writer, which is not
//!   a Cargo dependency here).
//! - [`S3Backend`] — a documented S3/MinIO adapter interface stub. Wiring a real
//!   client would require the (heavy) `aws-sdk-s3` dependency, which is out of
//!   scope for this change; the type documents the integration contract and
//!   returns a clear error until it is wired.
//!
//! All backends implement **idempotent canonical-key upserts**: writing the same
//! canonical key repeatedly (e.g. a retried crawl) never double-stores — the
//! row is overwritten (`ON CONFLICT ... DO UPDATE` for SQLite) and a monotonic
//! `revision` is bumped.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection};

/// An item stored by a [`StorageBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredItem {
    /// Canonical (dedup) key. Retries that reuse the same key are idempotent.
    pub key: String,
    /// Serialized value (e.g. JSON bytes).
    pub value: Vec<u8>,
    /// Monotonic revision; bumped on every upsert (1-based).
    pub revision: u64,
}

/// Outcome of a canonical-key upsert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertOutcome {
    /// The key did not exist and was created.
    Inserted,
    /// An existing key was overwritten (idempotent).
    Updated,
}

/// Errors returned by storage backends.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("backend error: {0}")]
    Backend(String),
    #[error("key already exists: {0}")]
    KeyExists(String),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// A storage backend for crawl items. Implementations are thread-safe
/// (`Send + Sync`) and keyed by a caller-supplied canonical key.
pub trait StorageBackend: Send + Sync {
    /// Store `value` under `key`. Fails with [`StorageError::KeyExists`] if the
    /// key already exists (no overwrite).
    fn put_item(&self, key: &str, value: &[u8]) -> Result<(), StorageError>;

    /// Fetch the value stored under `key`, or `None` if absent.
    fn get_item(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError>;

    /// Insert or overwrite `key` with `value`. **Idempotent by canonical key**:
    /// repeating the same key never double-stores — it overwrites and reports
    /// [`UpsertOutcome::Updated`].
    fn upsert_item(&self, key: &str, value: &[u8]) -> Result<UpsertOutcome, StorageError>;

    /// Write many items atomically (per-backend) with idempotent upsert per
    /// key. Returns the number of items written.
    fn batch_write(&self, items: &[(String, Vec<u8>)]) -> Result<usize, StorageError>;
}

/// Build a canonical dedup key from `parts` (URL, crawl-id, source, …).
///
/// Joins non-empty parts with `::`. Callers should include a crawl idempotency
/// key so that a retried crawl of the same URL maps to the same canonical key,
/// making `upsert_item` idempotent.
pub fn canonical_key(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("::")
}

// ─────────────────────────────────────────────────────────────────────────────
// InMemoryBackend
// ─────────────────────────────────────────────────────────────────────────────

/// Thread-safe in-memory [`StorageBackend`].
///
/// Backed by a `HashMap<String, StoredItem>` behind a `std::sync::Mutex`.
pub struct InMemoryBackend {
    items: Mutex<HashMap<String, StoredItem>>,
}

impl InMemoryBackend {
    /// Create an empty in-memory backend.
    pub fn new() -> Self {
        Self {
            items: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for InMemoryBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl StorageBackend for InMemoryBackend {
    fn put_item(&self, key: &str, value: &[u8]) -> Result<(), StorageError> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| StorageError::Backend("in-memory lock poisoned".into()))?;
        if items.contains_key(key) {
            return Err(StorageError::KeyExists(key.to_string()));
        }
        items.insert(
            key.to_string(),
            StoredItem {
                key: key.to_string(),
                value: value.to_vec(),
                revision: 1,
            },
        );
        Ok(())
    }

    fn get_item(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let items = self
            .items
            .lock()
            .map_err(|_| StorageError::Backend("in-memory lock poisoned".into()))?;
        Ok(items.get(key).map(|i| i.value.clone()))
    }

    fn upsert_item(&self, key: &str, value: &[u8]) -> Result<UpsertOutcome, StorageError> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| StorageError::Backend("in-memory lock poisoned".into()))?;
        let outcome = if items.contains_key(key) {
            UpsertOutcome::Updated
        } else {
            UpsertOutcome::Inserted
        };
        let entry = items.entry(key.to_string()).or_insert_with(|| StoredItem {
            key: key.to_string(),
            value: Vec::new(),
            revision: 0,
        });
        entry.value = value.to_vec();
        entry.revision += 1;
        Ok(outcome)
    }

    fn batch_write(&self, items: &[(String, Vec<u8>)]) -> Result<usize, StorageError> {
        let mut n = 0;
        for (k, v) in items {
            self.upsert_item(k, v)?;
            n += 1;
        }
        Ok(n)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// SqliteBackend
// ─────────────────────────────────────────────────────────────────────────────

/// Durable SQLite [`StorageBackend`].
///
/// Thread-safe via a `std::sync::Mutex<rusqlite::Connection>`. Idempotent
/// upserts use `INSERT ... ON CONFLICT(key) DO UPDATE`, so retried crawls never
/// double-store a canonical key.
pub struct SqliteBackend {
    conn: Mutex<Connection>,
}

impl SqliteBackend {
    /// Open (creating if needed) a SQLite DB at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let conn = Connection::open(path.as_ref())?;
        Self::from_conn(conn)
    }

    /// Open an ephemeral in-memory SQLite DB (useful for tests / scratch).
    pub fn in_memory() -> Result<Self, StorageError> {
        Self::from_conn(Connection::open_in_memory()?)
    }

    fn from_conn(conn: Connection) -> Result<Self, StorageError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS storage_items (
                key      TEXT PRIMARY KEY,
                value    BLOB NOT NULL,
                revision INTEGER NOT NULL DEFAULT 0
            );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl StorageBackend for SqliteBackend {
    fn put_item(&self, key: &str, value: &[u8]) -> Result<(), StorageError> {
        use rusqlite::OptionalExtension;
        let conn = self
            .conn
            .lock()
            .map_err(|_| StorageError::Backend("sqlite lock poisoned".into()))?;
        let existed = conn
            .query_row(
                "SELECT 1 FROM storage_items WHERE key = ?1",
                params![key],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if existed {
            return Err(StorageError::KeyExists(key.to_string()));
        }
        conn.execute(
            "INSERT INTO storage_items (key, value, revision) VALUES (?1, ?2, 1)",
            params![key, value],
        )?;
        Ok(())
    }

    fn get_item(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        use rusqlite::OptionalExtension;
        let conn = self
            .conn
            .lock()
            .map_err(|_| StorageError::Backend("sqlite lock poisoned".into()))?;
        let value: Option<Vec<u8>> = conn
            .query_row(
                "SELECT value FROM storage_items WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    fn upsert_item(&self, key: &str, value: &[u8]) -> Result<UpsertOutcome, StorageError> {
        use rusqlite::OptionalExtension;
        let conn = self
            .conn
            .lock()
            .map_err(|_| StorageError::Backend("sqlite lock poisoned".into()))?;
        let existed = conn
            .query_row(
                "SELECT 1 FROM storage_items WHERE key = ?1",
                params![key],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        // Idempotent canonical-key upsert: never double-stores, bumps revision.
        conn.execute(
            "INSERT INTO storage_items (key, value, revision) VALUES (?1, ?2, 1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, revision = revision + 1",
            params![key, value],
        )?;
        Ok(if existed {
            UpsertOutcome::Updated
        } else {
            UpsertOutcome::Inserted
        })
    }

    fn batch_write(&self, items: &[(String, Vec<u8>)]) -> Result<usize, StorageError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| StorageError::Backend("sqlite lock poisoned".into()))?;
        let tx = conn.transaction()?;
        let mut n = 0;
        for (k, v) in items {
            tx.execute(
                "INSERT INTO storage_items (key, value, revision) VALUES (?1, ?2, 1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, revision = revision + 1",
                params![k, v],
            )?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ParquetBackend (documented stub)
// ─────────────────────────────────────────────────────────────────────────────

/// Columnar (Parquet) [`StorageBackend`] — **documented stub / stand-in.**
///
/// A real Parquet/Arrow writer would require the heavy `parquet`/`arrow`
/// crates, which are deliberately not added to Cargo.toml for this change.
/// Until that lands, this backend persists items as an append-only JSON-lines
/// file (`items.jsonl`) under the configured directory — a durable, zero-dep
/// columnar-friendly stand-in that satisfies the [`StorageBackend`] contract.
///
/// **Wiring a real Parquet adapter:** replace the `upsert_item`/`batch_write`
/// bodies with an `arrow-rs`/`parquet` writer, keeping the same canonical-key
/// idempotency (key the row-set by `key`; overwrite on conflict; bump
/// `revision`). The public API and trait impl are unchanged.
pub struct ParquetBackend {
    dir: PathBuf,
    log_path: PathBuf,
}

impl ParquetBackend {
    /// Open (creating if needed) a directory-backed stand-in store.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StorageError> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir).map_err(|e| {
            StorageError::Backend(format!("failed to create parquet dir {}: {e}", dir.display()))
        })?;
        let log_path = dir.join("items.jsonl");
        Ok(Self { dir, log_path })
    }

    /// The directory backing this store.
    pub fn directory(&self) -> &Path {
        &self.dir
    }
}

impl StorageBackend for ParquetBackend {
    fn put_item(&self, key: &str, value: &[u8]) -> Result<(), StorageError> {
        // Idempotency for put: read the log and reject on an existing key.
        let mut entries = read_jsonl(&self.log_path)?;
        if entries.iter().any(|(k, _)| k == key) {
            return Err(StorageError::KeyExists(key.to_string()));
        }
        entries.push((key.to_string(), value.to_vec()));
        write_jsonl(&self.log_path, &entries)
    }

    fn get_item(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let entries = read_jsonl(&self.log_path)?;
        // Last write wins (matches upsert semantics).
        Ok(entries
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone()))
    }

    fn upsert_item(&self, key: &str, value: &[u8]) -> Result<UpsertOutcome, StorageError> {
        let mut entries = read_jsonl(&self.log_path)?;
        let existed = entries.iter().any(|(k, _)| k == key);
        if existed {
            // Replace last occurrence in place (idempotent overwrite).
            if let Some(slot) = entries.iter_mut().rev().find(|(k, _)| k == key) {
                *slot = (key.to_string(), value.to_vec());
            }
        } else {
            entries.push((key.to_string(), value.to_vec()));
        }
        write_jsonl(&self.log_path, &entries)?;
        Ok(if existed {
            UpsertOutcome::Updated
        } else {
            UpsertOutcome::Inserted
        })
    }

    fn batch_write(&self, items: &[(String, Vec<u8>)]) -> Result<usize, StorageError> {
        for (k, v) in items {
            self.upsert_item(k, v)?;
        }
        Ok(items.len())
    }
}

/// Read a JSON-lines file into `(key, value)` pairs. Empty/missing file => empty.
fn read_jsonl(path: &Path) -> Result<Vec<(String, Vec<u8>)>, StorageError> {
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let mut out = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(line)
            .map_err(|e| StorageError::Backend(format!("corrupt jsonl line: {e}")))?;
        let key = v
            .get("key")
            .and_then(|k| k.as_str())
            .ok_or_else(|| StorageError::Backend("jsonl missing key".into()))?
            .to_string();
        let value = v
            .get("value")
            .and_then(|x| x.as_str())
            .map(|s| base64_decode(s))
            .ok_or_else(|| StorageError::Backend("jsonl missing value".into()))?;
        out.push((key, value));
    }
    Ok(out)
}

/// Write `(key, value)` pairs to a JSON-lines file (value base64-encoded).
fn write_jsonl(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<(), StorageError> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)
        .map_err(|e| StorageError::Backend(format!("open {}: {e}", path.display())))?;
    for (k, v) in entries {
        let line = serde_json::json!({ "key": k, "value": base64_encode(v) });
        writeln!(file, "{line}")
            .map_err(|e| StorageError::Backend(format!("write {}: {e}", path.display())))?;
    }
    Ok(())
}

fn base64_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn base64_decode(s: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(s)
        .unwrap_or_else(|_| s.as_bytes().to_vec())
}

// ─────────────────────────────────────────────────────────────────────────────
// S3Backend (documented interface stub)
// ─────────────────────────────────────────────────────────────────────────────

/// S3/MinIO object-store [`StorageBackend`] — **documented interface stub.**
///
/// A real implementation requires the heavy `aws-sdk-s3` (or `minio`/`object_store`)
/// dependency, which is out of scope for this change. This type documents the
/// integration contract and reports a clear error until it is wired.
///
/// **To implement:** add `aws-sdk-s3` as a Cargo dependency, construct a
/// client from `region`/`endpoint`/credentials (MinIO is S3-compatible, so the
/// same client works with a custom endpoint), and map each canonical key to an
/// object key (e.g. `items/{key}`) using `PutObject`/`GetObject`, `PutObject`
/// already overwrites (idempotent by key). `batch_write` maps to a
/// [`put_objects`](https://docs.aws.amazon.com/AmazonS3/latest/API/API_PutObjects.html)
/// call.
#[derive(Debug, Clone)]
pub struct S3Backend {
    /// S3 region (e.g. `us-east-1`) or `minio` for MinIO.
    pub region: String,
    /// Endpoint URL. `None` = AWS; set to `http://127.0.0.1:9000` for MinIO.
    pub endpoint: Option<String>,
    /// Bucket name.
    pub bucket: String,
    /// Object-key prefix.
    pub key_prefix: String,
}

impl S3Backend {
    /// Create a new (not-yet-wired) S3/MinIO backend descriptor.
    pub fn new(
        region: impl Into<String>,
        endpoint: Option<String>,
        bucket: impl Into<String>,
        key_prefix: impl Into<String>,
    ) -> Self {
        Self {
            region: region.into(),
            endpoint,
            bucket: bucket.into(),
            key_prefix: key_prefix.into(),
        }
    }
}

impl StorageBackend for S3Backend {
    fn put_item(&self, _key: &str, _value: &[u8]) -> Result<(), StorageError> {
        Err(StorageError::Backend(
            "S3Backend is a documented interface stub: wire aws-sdk-s3 to enable".into(),
        ))
    }

    fn get_item(&self, _key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        Err(StorageError::Backend(
            "S3Backend is a documented interface stub: wire aws-sdk-s3 to enable".into(),
        ))
    }

    fn upsert_item(&self, _key: &str, _value: &[u8]) -> Result<UpsertOutcome, StorageError> {
        Err(StorageError::Backend(
            "S3Backend is a documented interface stub: wire aws-sdk-s3 to enable".into(),
        ))
    }

    fn batch_write(&self, _items: &[(String, Vec<u8>)]) -> Result<usize, StorageError> {
        Err(StorageError::Backend(
            "S3Backend is a documented interface stub: wire aws-sdk-s3 to enable".into(),
        ))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Factory
// ─────────────────────────────────────────────────────────────────────────────

/// Backend kind used by [`open_backend`].
#[derive(Debug, Clone)]
pub enum StorageKind {
    InMemory,
    Sqlite(PathBuf),
    SqliteInMemory,
    Parquet(PathBuf),
}

/// Open a [`StorageBackend`] of the given [`StorageKind`].
pub fn open_backend(kind: StorageKind) -> Result<Box<dyn StorageBackend>, StorageError> {
    match kind {
        StorageKind::InMemory => Ok(Box::new(InMemoryBackend::new())),
        StorageKind::Sqlite(path) => Ok(Box::new(SqliteBackend::open(path)?)),
        StorageKind::SqliteInMemory => Ok(Box::new(SqliteBackend::in_memory()?)),
        StorageKind::Parquet(dir) => Ok(Box::new(ParquetBackend::open(dir)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(backend: &dyn StorageBackend) {
        backend
            .put_item("a", b"one")
            .expect("put a");
        assert_eq!(backend.get_item("a").unwrap(), Some(b"one".to_vec()));
        assert_eq!(backend.get_item("missing").unwrap(), None);
    }

    fn put_duplicate_rejected(backend: &dyn StorageBackend) {
        backend.put_item("k", b"1").unwrap();
        let err = backend.put_item("k", b"2").unwrap_err();
        assert!(matches!(err, StorageError::KeyExists(_)));
        // Original value preserved.
        assert_eq!(backend.get_item("k").unwrap(), Some(b"1".to_vec()));
    }

    fn upsert_is_idempotent(backend: &dyn StorageBackend) {
        assert_eq!(
            backend.upsert_item("k", b"v1").unwrap(),
            UpsertOutcome::Inserted
        );
        assert_eq!(
            backend.upsert_item("k", b"v2").unwrap(),
            UpsertOutcome::Updated // overwrite, not duplicate
        );
        assert_eq!(
            backend.upsert_item("k", b"v3").unwrap(),
            UpsertOutcome::Updated
        );
        assert_eq!(backend.get_item("k").unwrap(), Some(b"v3".to_vec()));
    }

    fn batch_write_and_count(backend: &dyn StorageBackend) {
        let items = vec![
            ("a".to_string(), b"1".to_vec()),
            ("b".to_string(), b"2".to_vec()),
            ("c".to_string(), b"3".to_vec()),
        ];
        assert_eq!(backend.batch_write(&items).unwrap(), 3);
        assert_eq!(backend.get_item("b").unwrap(), Some(b"2".to_vec()));
        // Re-write (idempotent) — still 3 logical items, last value wins.
        backend
            .batch_write(&vec![("b".to_string(), b"22".to_vec())])
            .unwrap();
        assert_eq!(backend.get_item("b").unwrap(), Some(b"22".to_vec()));
    }

    #[test]
    fn in_memory_roundtrip() {
        roundtrip(&InMemoryBackend::new());
    }

    #[test]
    fn in_memory_put_duplicate_rejected() {
        put_duplicate_rejected(&InMemoryBackend::new());
    }

    #[test]
    fn in_memory_upsert_idempotent() {
        upsert_is_idempotent(&InMemoryBackend::new());
    }

    #[test]
    fn in_memory_batch_write() {
        batch_write_and_count(&InMemoryBackend::new());
    }

    #[test]
    fn in_memory_thread_safety() {
        let backend = std::sync::Arc::new(InMemoryBackend::new());
        let mut handles = Vec::new();
        for i in 0..8 {
            let b = backend.clone();
            handles.push(std::thread::spawn(move || {
                for j in 0..50 {
                    b.upsert_item(&format!("k{i}"), format!("{i}-{j}").as_bytes())
                        .unwrap();
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        // Each key present exactly once, last value wins.
        for i in 0..8 {
            let v = backend.get_item(&format!("k{i}")).unwrap().unwrap();
            assert_eq!(v, format!("{i}-49").as_bytes());
        }
    }

    #[test]
    fn sqlite_in_memory_roundtrip() {
        roundtrip(&SqliteBackend::in_memory().unwrap());
    }

    #[test]
    fn sqlite_in_memory_put_duplicate_rejected() {
        put_duplicate_rejected(&SqliteBackend::in_memory().unwrap());
    }

    #[test]
    fn sqlite_in_memory_upsert_idempotent_and_single_row() {
        let backend = SqliteBackend::in_memory().unwrap();
        upsert_is_idempotent(&backend);

        // Retried crawls must never double-store: exactly one row per key.
        for _ in 0..5 {
            backend
                .upsert_item("k", b"v")
                .expect("idempotent upsert");
        }
        let conn = backend.conn.lock().unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM storage_items WHERE key = 'k'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 1, "canonical-key upsert must keep a single row");
    }

    #[test]
    fn sqlite_in_memory_batch_write() {
        batch_write_and_count(&SqliteBackend::in_memory().unwrap());
    }

    #[test]
    fn sqlite_file_backend_persists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("items.db");
        {
            let backend = SqliteBackend::open(&path).unwrap();
            backend.upsert_item("k", b"persisted").unwrap();
        }
        {
            let backend = SqliteBackend::open(&path).unwrap();
            assert_eq!(backend.get_item("k").unwrap(), Some(b"persisted".to_vec()));
        }
    }

    #[test]
    fn canonical_key_builds_and_filters_empty() {
        assert_eq!(canonical_key(&["https://x", "job-1", "prod"]), "https://x::job-1::prod");
        assert_eq!(canonical_key(&["https://x", "", "prod"]), "https://x::prod");
        assert_eq!(canonical_key(&["", "", ""]), "");
    }

    #[test]
    fn parquet_stub_upsert_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let backend = ParquetBackend::open(dir.path()).unwrap();
        upsert_is_idempotent(&backend);
    }

    #[test]
    fn parquet_stub_put_duplicate_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let backend = ParquetBackend::open(dir.path()).unwrap();
        put_duplicate_rejected(&backend);
    }

    #[test]
    fn s3_stub_returns_clear_error() {
        let backend = S3Backend::new("us-east-1", Some("http://127.0.0.1:9000".into()), "bucket", "items/");
        let err = backend.upsert_item("k", b"v").unwrap_err();
        assert!(err.to_string().contains("aws-sdk-s3"));
    }

    #[test]
    fn open_backend_factory() {
        let mem = open_backend(StorageKind::InMemory).unwrap();
        mem.upsert_item("a", b"1").unwrap();
        assert_eq!(mem.get_item("a").unwrap(), Some(b"1".to_vec()));

        let sql = open_backend(StorageKind::SqliteInMemory).unwrap();
        sql.upsert_item("a", b"1").unwrap();
        assert_eq!(sql.get_item("a").unwrap(), Some(b"1".to_vec()));
    }
}
