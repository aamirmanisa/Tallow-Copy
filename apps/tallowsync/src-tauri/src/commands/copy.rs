use serde::Serialize;
use specta::Type;
use std::path::Path;
use std::time::Instant;
use tauri::ipc::Channel;

use crate::progress::CopyProgress;

#[derive(Serialize, Clone, Type)]
pub struct CopyResult {
    pub files_copied: u32,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
    pub errors: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn copy_files(
    src: String,
    dest: String,
    on_progress: Channel<CopyProgress>,
) -> Result<CopyResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = Instant::now();
        let src_path = Path::new(&src);
        let dest_path = Path::new(&dest);

        let mut files_copied = 0u32;
        let mut bytes_transferred = 0u64;
        let mut errors = Vec::new();
        let mut last_progress = Instant::now();

        if src_path.is_file() {
            // Single file copy
            let _ = on_progress.send(CopyProgress::Scanning { files_found: 1 });

            match tallow::stdlib::transfer::copy_file_with_fallback(src_path, dest_path) {
                Ok(bytes) => {
                    files_copied = 1;
                    bytes_transferred = bytes;
                    let _ = on_progress.send(CopyProgress::Copying {
                        file: src.clone(),
                        bytes_done: bytes,
                        bytes_total: bytes,
                        percent: 100.0,
                    });
                }
                Err(e) => errors.push(format!("{}: {}", src, e)),
            }
        } else if src_path.is_dir() {
            // Directory copy: walk and copy each file
            let mut file_list = Vec::new();
            collect_files(src_path, &mut file_list);

            let total_files = file_list.len() as u32;
            let _ = on_progress.send(CopyProgress::Scanning {
                files_found: total_files,
            });

            let total_bytes: u64 = file_list
                .iter()
                .filter_map(|f| std::fs::metadata(f).ok())
                .map(|m| m.len())
                .sum();

            for file_path in &file_list {
                let rel = file_path.strip_prefix(src_path).unwrap_or(file_path);
                let target = dest_path.join(rel);

                // Create parent directories
                if let Some(parent) = target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }

                match tallow::stdlib::transfer::copy_file_with_fallback(file_path, &target) {
                    Ok(bytes) => {
                        files_copied += 1;
                        bytes_transferred += bytes;

                        // Throttle progress to 60fps (16ms)
                        if last_progress.elapsed().as_millis() >= 16 {
                            let percent = if total_bytes > 0 {
                                (bytes_transferred as f64 / total_bytes as f64) * 100.0
                            } else {
                                0.0
                            };
                            let _ = on_progress.send(CopyProgress::Copying {
                                file: file_path.to_string_lossy().to_string(),
                                bytes_done: bytes_transferred,
                                bytes_total: total_bytes,
                                percent,
                            });
                            last_progress = Instant::now();
                        }
                    }
                    Err(e) => {
                        errors.push(format!("{}: {}", file_path.display(), e));
                        let _ = on_progress.send(CopyProgress::Error {
                            message: format!("{}: {}", file_path.display(), e),
                        });
                    }
                }
            }
        } else {
            return Err(format!("Source path does not exist: {}", src));
        }

        let elapsed_ms = start.elapsed().as_millis() as u64;

        let _ = on_progress.send(CopyProgress::Complete {
            files_copied,
            bytes_total: bytes_transferred,
            elapsed_ms,
        });

        Ok(CopyResult {
            files_copied,
            bytes_transferred,
            elapsed_ms,
            errors,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn fast_copy(src: String, dest: String) -> Result<CopyResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = Instant::now();
        let src_path = Path::new(&src);
        let dest_path = Path::new(&dest);

        match tallow::stdlib::transfer::copy_file_with_fallback(src_path, dest_path) {
            Ok(bytes) => Ok(CopyResult {
                files_copied: 1,
                bytes_transferred: bytes,
                elapsed_ms: start.elapsed().as_millis() as u64,
                errors: vec![],
            }),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Recursively collect all files in a directory.
fn collect_files(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_files(&path, files);
            } else {
                files.push(path);
            }
        }
    }
}
