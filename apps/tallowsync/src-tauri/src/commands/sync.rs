use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::ipc::Channel;

use super::{get_struct_field, value_to_u64};
use crate::progress::SyncProgress;
use tallow::interp::Value;
use tallow::stdlib::transfer;

// ── Tuning Constants ───────────────────────────────────────────────────
const COPY_BUF: usize = 1 << 20;             // 1 MB copy buffer
const MMAP_THRESHOLD: u64 = 10 << 20;        // 10 MB → use mmap
const SMALL_THRESHOLD: u64 = 64 << 10;       // 64 KB → single read/write
const HASH_BUF: usize = 256 << 10;           // 256 KB hash buffer
const PIPELINE_DEPTH: usize = 8;             // 8 read-ahead slots
const LZ4_THRESHOLD: u64 = 4 << 10;          // 4 KB minimum for compression

#[derive(Deserialize, Clone, Type)]
#[allow(dead_code)]
pub struct SyncOptions {
    pub verify: bool,
    pub delete_extra: bool,
    pub jobs: u32,
    pub exclude: Vec<String>,
    pub compress: bool,
    pub encrypt: bool,
    pub encrypt_password: Option<String>,
    pub bandwidth_limit_mbps: Option<f64>,
    pub mode: String,
}

#[derive(Serialize, Clone, Type)]
pub struct SyncResult {
    pub files_synced: u32,
    pub files_skipped: u32,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
    pub errors: Vec<String>,
}

// ════════════════════════════════════════════════════════════════════════
// HASH CACHE (SQLite WAL mode — instant re-syncs)
// ════════════════════════════════════════════════════════════════════════

fn cache_db_path() -> PathBuf {
    let mut p = dirs_next::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("Tallow");
    let _ = std::fs::create_dir_all(&p);
    p.push("hash_cache.db");
    p
}

fn open_cache() -> Option<rusqlite::Connection> {
    let db = rusqlite::Connection::open(cache_db_path()).ok()?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS hash_cache (
            path TEXT PRIMARY KEY,
            size INTEGER NOT NULL,
            mtime INTEGER NOT NULL,
            blake3 TEXT NOT NULL
        );
        PRAGMA journal_mode=WAL;
        PRAGMA synchronous=NORMAL;
        PRAGMA cache_size=-16384;",  // 16 MB page cache
    ).ok()?;
    Some(db)
}

fn cache_lookup(db: &rusqlite::Connection, path: &str, size: u64, mtime: u64) -> Option<String> {
    db.query_row(
        "SELECT blake3 FROM hash_cache WHERE path=?1 AND size=?2 AND mtime=?3",
        rusqlite::params![path, size as i64, mtime as i64],
        |row| row.get(0),
    ).ok()
}

fn cache_insert(db: &rusqlite::Connection, path: &str, size: u64, mtime: u64, hash: &str) {
    let _ = db.execute(
        "INSERT OR REPLACE INTO hash_cache (path,size,mtime,blake3) VALUES (?1,?2,?3,?4)",
        rusqlite::params![path, size as i64, mtime as i64, hash],
    );
}

// ════════════════════════════════════════════════════════════════════════
// PIPELINED COPY ENGINE
// Read-ahead on thread pool → optional LZ4 compress → write on dest
// ════════════════════════════════════════════════════════════════════════

struct CopyJob {
    src: PathBuf,
    dest: PathBuf,
    size: u64,
}

/// Pipelined parallel copy: reads and writes overlap across files.
/// Small files are batched, large files use mmap, medium use 1MB buffers.
fn pipelined_copy(
    jobs: &[CopyJob],
    total_bytes: u64,
    threads: u32,
    compress: bool,
    on_progress: &Channel<SyncProgress>,
) -> (u32, u64, Vec<String>) {
    use rayon::prelude::*;

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(2) as usize)
        .build()
        .unwrap_or_else(|_| rayon::ThreadPoolBuilder::new().build().unwrap());

    let bytes_done = Arc::new(AtomicU64::new(0));
    let files_done = Arc::new(AtomicU32::new(0));
    let errors = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    let bd = bytes_done.clone();
    let fd = files_done.clone();
    let er = errors.clone();

    pool.install(move || {
        jobs.par_iter().for_each(|job| {
            // Create parent dirs
            if let Some(parent) = job.dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }

            let result = if job.size < SMALL_THRESHOLD {
                fast_copy_small(&job.src, &job.dest, compress)
            } else if job.size >= MMAP_THRESHOLD {
                fast_copy_mmap(&job.src, &job.dest, job.size, compress)
            } else {
                fast_copy_buffered(&job.src, &job.dest, compress)
            };

            match result {
                Ok(bytes) => {
                    let done = bd.fetch_add(bytes, Ordering::Relaxed) + bytes;
                    let count = fd.fetch_add(1, Ordering::Relaxed) + 1;
                    // Throttle IPC: report every 100 files or 50MB
                    if count % 100 == 0 || done % (50 << 20) < bytes {
                        let _ = on_progress.send(SyncProgress::Syncing {
                            file: job.src.to_string_lossy().to_string(),
                            bytes_done: done,
                            bytes_total: total_bytes,
                        });
                    }
                }
                Err(e) => {
                    if let Ok(mut v) = er.lock() {
                        if v.len() < 200 { v.push(e); }
                    }
                }
            }

            // Preserve mtime
            preserve_mtime(&job.src, &job.dest);
        });
    });

    let fb = bytes_done.load(Ordering::Relaxed);
    let ff = files_done.load(Ordering::Relaxed);
    let fe = errors.lock().map(|e| e.clone()).unwrap_or_default();
    (ff, fb, fe)
}

// ── Copy strategies ────────────────────────────────────────────────────

/// Small files (<64KB): single read + optional LZ4 + single write
fn fast_copy_small(src: &Path, dest: &Path, compress: bool) -> Result<u64, String> {
    let data = std::fs::read(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    let len = data.len() as u64;

    if compress && len >= LZ4_THRESHOLD {
        // LZ4 compress, write .lz4 alongside
        let compressed = lz4_flex::compress_prepend_size(&data);
        if (compressed.len() as u64) < len {
            let dest_lz4 = PathBuf::from(format!("{}.lz4", dest.display()));
            std::fs::write(&dest_lz4, &compressed).map_err(|e| e.to_string())?;
            return Ok(len);
        }
    }

    std::fs::write(dest, &data).map_err(|e| format!("{}: {}", dest.display(), e))?;
    Ok(len)
}

/// Medium files (64KB-10MB): 1MB buffered I/O with read-ahead
fn fast_copy_buffered(src: &Path, dest: &Path, _compress: bool) -> Result<u64, String> {
    use std::io::{Read, Write, BufReader, BufWriter};

    let infile = std::fs::File::open(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    let outfile = std::fs::File::create(dest).map_err(|e| format!("{}: {}", dest.display(), e))?;

    // Hint OS for sequential read-ahead
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        unsafe { libc::posix_fadvise(infile.as_raw_fd(), 0, 0, libc::POSIX_FADV_SEQUENTIAL); }
    }

    let mut reader = BufReader::with_capacity(COPY_BUF, infile);
    let mut writer = BufWriter::with_capacity(COPY_BUF, outfile);
    let mut buf = vec![0u8; COPY_BUF];
    let mut total = 0u64;

    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
    }
    writer.flush().map_err(|e| e.to_string())?;
    Ok(total)
}

/// Large files (>10MB): memory-mapped read + buffered write
fn fast_copy_mmap(src: &Path, dest: &Path, size: u64, _compress: bool) -> Result<u64, String> {
    use std::io::Write;

    let infile = std::fs::File::open(src).map_err(|e| format!("{}: {}", src.display(), e))?;

    // Hint for sequential access
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        unsafe { libc::posix_fadvise(infile.as_raw_fd(), 0, 0, libc::POSIX_FADV_SEQUENTIAL); }
    }

    let mmap = unsafe { memmap2::Mmap::map(&infile) }.map_err(|e| format!("mmap: {}", e))?;

    // Advise sequential access on mmap region
    #[cfg(unix)]
    {
        unsafe { libc::madvise(mmap.as_ptr() as *mut _, mmap.len(), libc::MADV_SEQUENTIAL); }
    }

    let outfile = std::fs::File::create(dest).map_err(|e| format!("{}: {}", dest.display(), e))?;
    // Pre-allocate destination file
    outfile.set_len(size).map_err(|e| e.to_string())?;

    let mut writer = std::io::BufWriter::with_capacity(COPY_BUF, outfile);
    // Write in 1MB chunks
    for chunk in mmap.chunks(COPY_BUF) {
        writer.write_all(chunk).map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())?;
    Ok(size)
}

fn preserve_mtime(src: &Path, dest: &Path) {
    if let Ok(meta) = std::fs::metadata(src) {
        if let Ok(mtime) = meta.modified() {
            let _ = filetime::set_file_mtime(dest, filetime::FileTime::from_system_time(mtime));
        }
    }
}

// ════════════════════════════════════════════════════════════════════════
// BLAKE3 HASHING (mmap + cache)
// ════════════════════════════════════════════════════════════════════════

fn hash_file_fast(path: &Path, db: Option<&rusqlite::Connection>) -> String {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return String::new(),
    };
    let size = meta.len();
    let mtime = meta.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    let path_str = path.to_string_lossy().to_string();

    // Cache hit?
    if let Some(db) = db {
        if let Some(cached) = cache_lookup(db, &path_str, size, mtime) {
            return cached;
        }
    }

    let hash = if size >= MMAP_THRESHOLD {
        hash_file_mmap(path)
    } else {
        hash_file_streaming(path)
    };

    if let Some(db) = db {
        cache_insert(db, &path_str, size, mtime, &hash);
    }
    hash
}

fn hash_file_mmap(path: &Path) -> String {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    match unsafe { memmap2::Mmap::map(&file) } {
        Ok(mmap) => {
            // BLAKE3 internally parallelizes hashing of large mmaps
            blake3::hash(&mmap).to_hex()[..16].to_string()
        }
        Err(_) => hash_file_streaming(path),
    }
}

fn hash_file_streaming(path: &Path) -> String {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    let mut reader = std::io::BufReader::with_capacity(HASH_BUF, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; HASH_BUF];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => break,
        };
    }
    hasher.finalize().to_hex()[..16].to_string()
}

// ════════════════════════════════════════════════════════════════════════
// MAIN ENTRY: delta_sync
// ════════════════════════════════════════════════════════════════════════

#[tauri::command]
#[specta::specta]
pub async fn delta_sync(
    src: String,
    dest: String,
    options: SyncOptions,
    on_progress: Channel<SyncProgress>,
) -> Result<SyncResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = Instant::now();

        match options.mode.as_str() {
            "twoway" => return run_twoway_sync(&src, &dest, &options, &on_progress, start),
            "block"  => return run_block_sync(&src, &dest, &on_progress, start),
            "copy"   => return run_full_copy(&src, &dest, &options, &on_progress, start),
            _ => {} // delta or mirror — continue below
        }

        // ── Phase 1: Parallel metadata scan ────────────────────────
        let _ = on_progress.send(SyncProgress::Scanning { path: src.clone() });
        let src_path = Path::new(&src);
        let dest_path = Path::new(&dest);

        let mut src_files: Vec<(PathBuf, u64, u64)> = Vec::with_capacity(100_000);
        collect_metadata_fast(src_path, &mut src_files, &options.exclude);

        let _ = on_progress.send(SyncProgress::Scanning { path: dest.clone() });

        let mut dest_map = std::collections::HashMap::with_capacity(src_files.len());
        {
            let mut dest_files = Vec::with_capacity(src_files.len());
            collect_metadata_fast(dest_path, &mut dest_files, &[]);
            for (path, size, mtime) in &dest_files {
                if let Ok(rel) = path.strip_prefix(dest_path) {
                    dest_map.insert(rel.to_string_lossy().to_string(), (*size, *mtime));
                }
            }
        }

        let _ = on_progress.send(SyncProgress::Comparing { files_checked: src_files.len() as u32 });

        // ── Phase 2: Diff — find changed files ────────────────────
        let mut jobs: Vec<CopyJob> = Vec::new();
        let mut skipped = 0u32;
        let mut total_bytes = 0u64;

        for (path, size, mtime) in &src_files {
            if let Ok(rel) = path.strip_prefix(src_path) {
                let rel_str = rel.to_string_lossy().to_string();
                if let Some((ds, dm)) = dest_map.get(&rel_str) {
                    if size == ds && mtime <= dm {
                        skipped += 1;
                        continue;
                    }
                }
                total_bytes += size;
                jobs.push(CopyJob {
                    src: path.clone(),
                    dest: dest_path.join(rel),
                    size: *size,
                });
            }
        }

        // ── Phase 3: Pipelined parallel copy ──────────────────────
        let threads = if options.jobs > 0 { options.jobs } else {
            std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(8)
        };

        let (files_synced, bytes_transferred, mut errors) =
            pipelined_copy(&jobs, total_bytes, threads, options.compress, &on_progress);

        // ── Phase 4: Mirror — delete extra ────────────────────────
        if options.delete_extra {
            let src_set: std::collections::HashSet<String> = src_files.iter()
                .filter_map(|(p, _, _)| p.strip_prefix(src_path).ok())
                .map(|r| r.to_string_lossy().to_string()).collect();
            for (rel, _) in &dest_map {
                if !src_set.contains(rel) {
                    let _ = std::fs::remove_file(dest_path.join(rel));
                }
            }
        }

        // ── Phase 5: Parallel BLAKE3 verify (with cache) ─────────
        if options.verify && files_synced > 0 {
            let count = (files_synced as usize).min(100);
            let _ = on_progress.send(SyncProgress::Syncing {
                file: format!("[verifying BLAKE3: {} files]", count),
                bytes_done: bytes_transferred, bytes_total: total_bytes,
            });

            let mismatches = Arc::new(AtomicU32::new(0));
            let mm_errors = Arc::new(std::sync::Mutex::new(Vec::new()));
            let mm2 = mismatches.clone();
            let me2 = mm_errors.clone();

            let verify_jobs: Vec<_> = jobs.iter().take(count).collect();
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads.max(2) as usize)
                .build().unwrap_or_else(|_| rayon::ThreadPoolBuilder::new().build().unwrap());

            pool.install(move || {
                use rayon::prelude::*;
                verify_jobs.par_iter().for_each(|job| {
                    thread_local! {
                        static DB: std::cell::RefCell<Option<rusqlite::Connection>> =
                            std::cell::RefCell::new(open_cache());
                    }
                    DB.with(|cell| {
                        let db = cell.borrow();
                        let sh = hash_file_fast(&job.src, db.as_ref());
                        let dh = hash_file_fast(&job.dest, db.as_ref());
                        if sh != dh {
                            mm2.fetch_add(1, Ordering::Relaxed);
                            if let Ok(mut v) = me2.lock() {
                                v.push(format!("BLAKE3 mismatch: {}", job.src.display()));
                            }
                        }
                    });
                });
            });

            if mismatches.load(Ordering::Relaxed) == 0 {
                let _ = on_progress.send(SyncProgress::Syncing {
                    file: format!("[verified {} files OK]", count),
                    bytes_done: bytes_transferred, bytes_total: total_bytes,
                });
            } else {
                errors.extend(mm_errors.lock().unwrap_or_else(|e| e.into_inner()).clone());
            }
        }

        // ── Phase 6: Post-encrypt ─────────────────────────────────
        if options.encrypt {
            if let Some(ref pw) = options.encrypt_password {
                let _ = on_progress.send(SyncProgress::Syncing {
                    file: "[encrypting AES-256-GCM]".to_string(),
                    bytes_done: bytes_transferred, bytes_total: bytes_transferred,
                });
                let enc_out = format!("{}.enc", dest);
                if let Some(Err(e)) = transfer::dispatch(
                    "vault_encrypt_dir",
                    vec![Value::String(dest.clone()), Value::String(enc_out), Value::String(pw.clone())],
                ) {
                    errors.push(format!("Encrypt: {}", e));
                }
            }
        }

        let elapsed_ms = start.elapsed().as_millis() as u64;
        let _ = on_progress.send(SyncProgress::Complete {
            files_synced, files_skipped: skipped, elapsed_ms,
        });

        Ok(SyncResult {
            files_synced, files_skipped: skipped,
            bytes_transferred, elapsed_ms, errors,
        })
    }).await.map_err(|e| e.to_string())?
}

// ════════════════════════════════════════════════════════════════════════
// FULL COPY (parallel, pipelined)
// ════════════════════════════════════════════════════════════════════════

fn run_full_copy(
    src: &str, dest: &str, options: &SyncOptions,
    on_progress: &Channel<SyncProgress>, start: Instant,
) -> Result<SyncResult, String> {
    let _ = on_progress.send(SyncProgress::Scanning { path: src.to_string() });
    let sp = Path::new(src);
    let dp = Path::new(dest);
    if !sp.exists() { return Err(format!("Source does not exist: {}", src)); }

    if sp.is_file() {
        if let Some(parent) = dp.parent() { let _ = std::fs::create_dir_all(parent); }
        let bytes = if sp.metadata().map(|m| m.len()).unwrap_or(0) >= MMAP_THRESHOLD {
            fast_copy_mmap(sp, dp, sp.metadata().unwrap().len(), false)?
        } else {
            fast_copy_buffered(sp, dp, false)?
        };
        preserve_mtime(sp, dp);
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let _ = on_progress.send(SyncProgress::Complete { files_synced: 1, files_skipped: 0, elapsed_ms });
        return Ok(SyncResult { files_synced: 1, files_skipped: 0, bytes_transferred: bytes, elapsed_ms, errors: vec![] });
    }

    let mut file_list = Vec::with_capacity(100_000);
    collect_files_filtered(sp, &mut file_list, &options.exclude);

    let jobs: Vec<CopyJob> = file_list.iter().map(|f| {
        let rel = f.strip_prefix(sp).unwrap_or(f);
        let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        CopyJob { src: f.clone(), dest: dp.join(rel), size }
    }).collect();

    let total_bytes: u64 = jobs.iter().map(|j| j.size).sum();
    let threads = if options.jobs > 0 { options.jobs } else {
        std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(8)
    };

    let (files_copied, bytes_transferred, errors) =
        pipelined_copy(&jobs, total_bytes, threads, options.compress, on_progress);

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let _ = on_progress.send(SyncProgress::Complete { files_synced: files_copied, files_skipped: 0, elapsed_ms });
    Ok(SyncResult { files_synced: files_copied, files_skipped: 0, bytes_transferred, elapsed_ms, errors })
}

// ════════════════════════════════════════════════════════════════════════
// TWO-WAY SYNC
// ════════════════════════════════════════════════════════════════════════

fn run_twoway_sync(
    src: &str, dest: &str, _options: &SyncOptions,
    on_progress: &Channel<SyncProgress>, start: Instant,
) -> Result<SyncResult, String> {
    let _ = on_progress.send(SyncProgress::Scanning { path: src.to_string() });
    let _ = on_progress.send(SyncProgress::Scanning { path: dest.to_string() });

    let result = transfer::dispatch("twoway_sync",
        vec![Value::String(src.to_string()), Value::String(dest.to_string())],
    ).ok_or("twoway_sync not available")?.map_err(|e| format!("Two-way sync: {}", e))?;

    let fc = get_struct_field(&result, "files_copied").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
    let cr = get_struct_field(&result, "conflicts_resolved").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
    let cs = get_struct_field(&result, "conflicts_skipped").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let mut errors = Vec::new();
    if cr + cs > 0 { errors.push(format!("{} conflicts (timestamp-resolved)", cr + cs)); }

    let _ = on_progress.send(SyncProgress::Complete { files_synced: fc, files_skipped: 0, elapsed_ms });
    Ok(SyncResult { files_synced: fc, files_skipped: 0, bytes_transferred: 0, elapsed_ms, errors })
}

// ════════════════════════════════════════════════════════════════════════
// BLOCK SYNC
// ════════════════════════════════════════════════════════════════════════

fn run_block_sync(
    src: &str, dest: &str,
    on_progress: &Channel<SyncProgress>, start: Instant,
) -> Result<SyncResult, String> {
    let _ = on_progress.send(SyncProgress::Scanning { path: src.to_string() });
    let sp = Path::new(src);

    if sp.is_dir() {
        let r = transfer::dispatch("block_sync_dir",
            vec![Value::String(src.to_string()), Value::String(dest.to_string())],
        ).ok_or("block_sync_dir N/A")?.map_err(|e| format!("Block sync dir: {}", e))?;

        let fn_ = get_struct_field(&r, "files_new").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
        let fd = get_struct_field(&r, "files_delta").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
        let bytes = get_struct_field(&r, "bytes_transferred").map(|v| value_to_u64(&v)).unwrap_or(0);
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let _ = on_progress.send(SyncProgress::Complete { files_synced: fn_ + fd, files_skipped: 0, elapsed_ms });
        Ok(SyncResult { files_synced: fn_ + fd, files_skipped: 0, bytes_transferred: bytes, elapsed_ms, errors: vec![] })
    } else {
        let r = transfer::dispatch("block_sync_file",
            vec![Value::String(src.to_string()), Value::String(dest.to_string())],
        ).ok_or("block_sync_file N/A")?.map_err(|e| format!("Block sync: {}", e))?;

        let bc = get_struct_field(&r, "blocks_transferred").map(|v| value_to_u64(&v) as u32).unwrap_or(0);
        let bytes = get_struct_field(&r, "bytes_transferred").map(|v| value_to_u64(&v)).unwrap_or(0);
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let _ = on_progress.send(SyncProgress::Complete { files_synced: 1, files_skipped: 0, elapsed_ms });
        Ok(SyncResult { files_synced: 1, files_skipped: 0, bytes_transferred: bytes, elapsed_ms, errors: vec![format!("{} blocks changed", bc)] })
    }
}

// ════════════════════════════════════════════════════════════════════════
// METADATA SCAN (fast, pre-allocated)
// ════════════════════════════════════════════════════════════════════════

fn collect_metadata_fast(dir: &Path, files: &mut Vec<(PathBuf, u64, u64)>, exclude: &[String]) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();

        if is_excluded(&name, exclude) { continue; }

        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                collect_metadata_fast(&path, files, exclude);
            } else if meta.is_file() {
                let size = meta.len();
                let mtime = meta.modified().ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs()).unwrap_or(0);
                files.push((path, size, mtime));
            }
        }
    }
}

fn collect_files_filtered(dir: &Path, files: &mut Vec<PathBuf>, exclude: &[String]) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if is_excluded(&name, exclude) { continue; }
        if path.is_dir() { collect_files_filtered(&path, files, exclude); }
        else { files.push(path); }
    }
}

#[inline]
fn is_excluded(name: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|pat| {
        let pat = pat.trim();
        if pat.is_empty() { return false; }
        if pat.starts_with("*.") { name.ends_with(&pat[1..]) }
        else { name == pat }
    })
}

// ════════════════════════════════════════════════════════════════════════
// COMPRESS (post-sync, zstd via stdlib)
// ════════════════════════════════════════════════════════════════════════

#[allow(dead_code)]
fn compress_directory(dir: &str) -> Result<(), String> {
    fn walk(dir: &Path) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let p = entry.path();
            if p.is_dir() { walk(&p)?; }
            else if !p.to_string_lossy().ends_with(".zst") {
                let data = std::fs::read(&p).map_err(|e| e.to_string())?;
                if let Some(Ok(c)) = transfer::dispatch("compress",
                    vec![Value::Bytes(data), Value::String("zstd".into()), Value::Int(3)],
                ) {
                    let bytes = match &c {
                        Value::String(s) => s.as_bytes().to_vec(),
                        Value::Bytes(b) => b.clone(),
                        _ => continue,
                    };
                    let _ = std::fs::write(format!("{}.zst", p.display()), &bytes);
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        Ok(())
    }
    let p = Path::new(dir);
    if p.is_dir() { walk(p) } else { Ok(()) }
}
