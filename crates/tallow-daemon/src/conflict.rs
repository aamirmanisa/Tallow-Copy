//! Conflict detection and resolution engine using version vectors.
//!
//! When two devices modify the same file independently, the version vector
//! comparison detects the conflict (both devices have version > last common
//! ancestor). The losing file is renamed with a `.sync-conflict-YYYYMMDD-HHMMSS-<device_id>`
//! suffix a la Syncthing.

use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// Outcome of conflict detection for a specific file path within a sync pair.
#[derive(Debug, Clone, PartialEq)]
pub enum ConflictStatus {
    /// Single writer, or one version is a strict ancestor of another.
    NoConflict,
    /// Two or more devices have independently edited the same file from a
    /// common ancestor — their version vectors have diverged.
    Conflict {
        /// Per-device (device_id, version, merkle_root) tuples.
        versions: Vec<(String, i64, Option<String>)>,
        /// Deterministically chosen winner (lexicographically smaller device_id
        /// when versions are tied, highest version otherwise).
        winner_device: String,
        /// The device whose file gets renamed to the conflict copy.
        loser_device: String,
    },
    /// A previous conflict was detected but has not yet been resolved.
    Unresolved,
}

/// Strategy the user can pick when resolving a conflict.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolutionStrategy {
    KeepMine,
    KeepTheirs,
    KeepBoth,
}

/// Result of a conflict resolution operation.
#[derive(Debug, Clone)]
pub struct Resolution {
    pub pair_id: String,
    pub relative_path: String,
    pub strategy: String,
    pub winner_path: String,
    pub conflict_path: Option<String>,
    pub resolved: bool,
}

// ---------------------------------------------------------------------------
// RED phase — signature stubs (tests are written first)
// ---------------------------------------------------------------------------

/// Inspect all file_versions rows for `relative_path` and determine whether
/// the device version vectors have diverged (conflict) or are consistent
/// (no conflict / ancestor relationship).
pub fn detect_conflict(
    conn: &Connection,
    sync_pair_id: &str,
    relative_path: &str,
) -> Result<ConflictStatus, String> {
    todo!("detect_conflict — RED phase")
}

/// Deterministic winner selection from a set of (device_id, version, merkle_root) tuples.
/// Returns `(winner_device_id, loser_device_id)`.
///
/// Rules:
/// 1. Highest version wins.
/// 2. Tied versions → lexicographically smaller device_id wins.
pub fn compute_winner(
    versions: &[(String, i64, Option<String>)],
) -> (String, String) {
    todo!("compute_winner — RED phase")
}

/// Rename the *loser* file at `path` to the Syncthing-style conflict copy name:
///
/// ```text
/// {stem}.sync-conflict-{YYYYMMDD-HHMMSS}-{device_id[:8]}{ext}
/// ```
///
/// Returns the conflict-file `PathBuf`.  If the conflict path already exists
/// a `-N` suffix is appended (e.g. `…-a1b2c3d4-2.txt`).
pub fn rename_conflict_copy(
    path: &Path,
    loser_device_id: &str,
) -> Result<PathBuf, String> {
    todo!("rename_conflict_copy — RED phase")
}

/// Apply a user-chosen resolution strategy.
///
/// * `keep-mine`  — keep the local device's version, delete the conflict copy.
/// * `keep-theirs` — keep the remote device's version; if the remote file is
///                   not available locally yet, restore from the conflict copy.
/// * `keep-both`  — preserve the original file AND the conflict copy on disk.
pub fn resolve_conflict(
    conn: &Connection,
    _state: &crate::AppState,
    pair_id: &str,
    relative_path: &str,
    strategy: &str,
) -> Result<Resolution, String> {
    todo!("resolve_conflict — RED phase")
}

/// Handle the edge case where one device *deletes* a file while the other
/// still has it (or has also edited it).
///
/// * If the non-deleting device has no newer edit → delete wins.
/// * If the non-deleting device has a newer edit → edit wins (file is
///   re-created on the deleting device's side).
/// * If both edited independently → conflict, preserve the non-deleting
///   version as a conflict copy.
pub fn handle_delete_conflict(
    conn: &Connection,
    _pair_id: &str,
    _relative_path: &str,
    _deleting_device: &str,
) -> Result<(), String> {
    todo!("handle_delete_conflict — RED phase")
}

// =========================================================================
// Tests — RED phase (must fail until implementation is written)
// =========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::fs;

    /// Create an in-memory SQLite DB with all sync-engine tables.
    fn setup_db() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory DB");

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sync_pairs (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                source_dir TEXT NOT NULL,
                dest_dir TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'active',
                device_id TEXT NOT NULL,
                config_json TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS device_states (
                device_id TEXT NOT NULL,
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                version INTEGER NOT NULL DEFAULT 0,
                last_seen_at TEXT NOT NULL,
                PRIMARY KEY (device_id, sync_pair_id)
            );

            CREATE TABLE IF NOT EXISTS file_versions (
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                relative_path TEXT NOT NULL,
                device_id TEXT NOT NULL,
                version INTEGER NOT NULL,
                merkle_root TEXT,
                size_bytes INTEGER NOT NULL,
                modified_at TEXT NOT NULL,
                PRIMARY KEY (sync_pair_id, relative_path, device_id)
            );

            CREATE TABLE IF NOT EXISTS sync_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                event TEXT NOT NULL,
                relative_path TEXT NOT NULL,
                detail TEXT,
                created_at TEXT NOT NULL
            );",
        )
        .expect("create sync tables");
        conn
    }

    /// Insert a sync_pair row and return its id.
    fn insert_pair(conn: &Connection, device_id: &str) -> String {
        let id = format!("pair-{}", uuid::Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO sync_pairs (id, name, source_dir, dest_dir, status, device_id, created_at, updated_at)
             VALUES (?1, 'test-pair', '/tmp/src', '/tmp/dst', 'active', ?2, ?3, ?3)",
            params![id, device_id, now],
        )
        .unwrap();
        id
    }

    /// Helper: insert a file_version row.
    fn insert_fv(
        conn: &Connection,
        pair_id: &str,
        path: &str,
        device_id: &str,
        version: i64,
        merkle: Option<&str>,
        size: i64,
    ) {
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR REPLACE INTO file_versions (sync_pair_id, relative_path, device_id, version, merkle_root, size_bytes, modified_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![pair_id, path, device_id, version, merkle, size, now],
        )
        .unwrap();
    }

    // ---- Test 1: single-device version → NoConflict -----------------------

    #[test]
    fn test_single_device_no_conflict() {
        let conn = setup_db();
        let pid = insert_pair(&conn, "dev-a");
        insert_fv(&conn, &pid, "notes.txt", "dev-a", 5, Some("abc"), 100);

        let status = detect_conflict(&conn, &pid, "notes.txt").unwrap();
        assert_eq!(status, ConflictStatus::NoConflict);
    }

    // ---- Test 2: ancestor (A=5, B=3) → NoConflict -----------------------

    #[test]
    fn test_ancestor_no_conflict() {
        let conn = setup_db();
        let pid = insert_pair(&conn, "dev-a");
        insert_fv(&conn, &pid, "notes.txt", "dev-a", 5, Some("abc"), 100);
        insert_fv(&conn, &pid, "notes.txt", "dev-b", 3, Some("abc"), 100);

        let status = detect_conflict(&conn, &pid, "notes.txt").unwrap();
        assert_eq!(status, ConflictStatus::NoConflict,
            "A=5 is ancestor of B=3 → no conflict");
    }

    // ---- Test 3: equal versions, different merkle → Conflict ------------

    #[test]
    fn test_equal_versions_diff_merkle_is_conflict() {
        let conn = setup_db();
        let pid = insert_pair(&conn, "dev-a");
        insert_fv(&conn, &pid, "notes.txt", "dev-a", 5, Some("aaa"), 100);
        insert_fv(&conn, &pid, "notes.txt", "dev-b", 5, Some("bbb"), 100);

        let status = detect_conflict(&conn, &pid, "notes.txt").unwrap();
        match status {
            ConflictStatus::Conflict { ref versions, ref winner_device, ref loser_device } => {
                assert_eq!(versions.len(), 2);
                assert!(!winner_device.is_empty());
                assert!(!loser_device.is_empty());
                assert_ne!(winner_device, loser_device);
            }
            other => panic!("expected Conflict, got {:?}", other),
        }
    }

    // ---- Test 4: majority version 4 (A=3, B=4, C=4) → NoConflict -------

    #[test]
    fn test_majority_version_no_conflict() {
        let conn = setup_db();
        let pid = insert_pair(&conn, "dev-a");
        insert_fv(&conn, &pid, "notes.txt", "dev-a", 3, Some("aaa"), 100);
        insert_fv(&conn, &pid, "notes.txt", "dev-b", 4, Some("bbb"), 100);
        insert_fv(&conn, &pid, "notes.txt", "dev-c", 4, Some("bbb"), 100);

        let status = detect_conflict(&conn, &pid, "notes.txt").unwrap();
        assert_eq!(status, ConflictStatus::NoConflict,
            "version 4 is max and consistent → no conflict");
    }

    // ---- Test 5: compute_winner tie-breaker (lexicographic) -------------

    #[test]
    fn test_compute_winner_equal_versions_lexicographic() {
        let versions = vec![
            ("dev-b".to_string(), 5, Some("aaa".to_string())),
            ("dev-a".to_string(), 5, Some("bbb".to_string())),
        ];
        let (winner, loser) = compute_winner(&versions);
        assert_eq!(winner, "dev-a", "lexicographically smaller wins ties");
        assert_eq!(loser, "dev-b");
    }

    #[test]
    fn test_compute_winner_highest_version_wins() {
        let versions = vec![
            ("dev-a".to_string(), 3, Some("aaa".to_string())),
            ("dev-b".to_string(), 7, Some("bbb".to_string())),
        ];
        let (winner, loser) = compute_winner(&versions);
        assert_eq!(winner, "dev-b");
        assert_eq!(loser, "dev-a");
    }

    // ---- Test 6: rename_conflict_copy creates expected filename ---------

    #[test]
    fn test_rename_conflict_copy_naming() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("report.txt");
        fs::write(&original, "loser content").unwrap();

        let result = rename_conflict_copy(&original, "a1b2c3d4e5f6a7b8");
        assert!(result.is_ok(), "rename should succeed: {:?}", result.err());

        let conflict_path = result.unwrap();
        let name = conflict_path.file_name().unwrap().to_str().unwrap();

        // Must follow: report.sync-conflict-YYYYMMDD-HHMMSS-a1b2c3d4.txt
        assert!(name.starts_with("report.sync-conflict-"), "got {}", name);
        assert!(name.ends_with(".txt"), "got {}", name);

        // Original should be gone (renamed away)
        assert!(!original.exists(), "original should be renamed");
        assert!(conflict_path.exists(), "conflict file should exist");
        // Content preserved
        assert_eq!(fs::read_to_string(&conflict_path).unwrap(), "loser content");
    }

    // ---- Test 7: resolve_conflict "keep-mine" ----------------------------

    #[test]
    #[should_panic]
    fn test_resolve_conflict_keep_mine() {
        // RED phase: function has todo!() — will panic
        let _ = resolve_conflict(
            &setup_db(),
            &dummy_state(),
            "p1",
            "notes.txt",
            "keep-mine",
        );
    }

    // ---- Test 8: resolve_conflict "keep-both" ----------------------------

    #[test]
    #[should_panic]
    fn test_resolve_conflict_keep_both() {
        // RED phase: function has todo!() — will panic
        let _ = resolve_conflict(
            &setup_db(),
            &dummy_state(),
            "p1",
            "notes.txt",
            "keep-both",
        );
    }

    // ---- Helper: create a dummy AppState for tests ------------------------

    fn dummy_state() -> crate::AppState {
        use std::sync::Arc;
        crate::AppState {
            config: crate::config::Config {
                data_dir: std::path::PathBuf::from("/tmp/tallow-test"),
                db_path: std::path::PathBuf::from("/tmp/tallow-test/tallow.db"),
                port: 0,
                bind_addr: String::new(),
                token: String::new(),
                token_path: std::path::PathBuf::from("/tmp/tallow-test/token"),
                port_file: std::path::PathBuf::from("/tmp/tallow-test/port"),
                concurrency_limit: 4,
                retry_base_ms: 1000,
                retry_max_ms: 60000,
                retry_jitter_ms: 500,
                watch_dirs: vec![],
                debounce_delay_ms: 2000,
                debounce_large_file_ms: 10000,
                large_file_threshold_bytes: 10485760,
                bandwidth_limit_bytes_per_sec: 0,
                bandwidth_schedule: vec![],
            },
            start_time: std::time::Instant::now(),
            db: Arc::new(tokio::sync::Mutex::new(setup_db())),
            progress_tx: tokio::sync::broadcast::channel::<crate::sse::ProgressEvent>(4).0,
            shutdown_tx: tokio::sync::watch::channel(false).0,
            device_id: "test-device-01".to_string(),
        }
    }

    // ---- Test 9: delete-wins semantics ------------------------------------

    #[test]
    fn test_delete_conflict_delete_wins() {
        let conn = setup_db();
        let pid = insert_pair(&conn, "dev-a");
        // dev-a deleted the file: version bumped, no file on disk scenario
        // For the test, we just check the function doesn't panic
        let result = handle_delete_conflict(&conn, &pid, "deleted.txt", "dev-a");
        // Expected to succeed (no error) — dev-a's delete should win
        assert!(result.is_ok());
    }
}
