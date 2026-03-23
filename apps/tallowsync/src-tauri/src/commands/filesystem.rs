use serde::Serialize;
use specta::Type;
use std::fs;
use std::path::Path;

#[derive(Serialize, Clone, Type)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub modified: u64,
    pub extension: Option<String>,
}

#[derive(Serialize, Clone, Type)]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub modified: u64,
    pub created: u64,
    pub readonly: bool,
    pub extension: Option<String>,
}

#[derive(Serialize, Clone, Type)]
pub struct DriveInfo {
    pub path: String,
    pub label: String,
    pub is_removable: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn list_directory(path: String) -> Result<Vec<FileEntry>, String> {
    tokio::task::spawn_blocking(move || {
        let dir = Path::new(&path);
        if !dir.is_dir() {
            return Err(format!("Not a directory: {}", path));
        }

        let mut dirs = Vec::new();
        let mut files = Vec::new();

        let entries = fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;

        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    // Skip entries we can't read (permission denied, etc.)
                    eprintln!("Skipping entry: {}", e);
                    continue;
                }
            };

            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            let name = entry.file_name().to_string_lossy().to_string();
            let file_path = entry.path().to_string_lossy().to_string();
            let is_dir = metadata.is_dir();
            let size = if is_dir { 0 } else { metadata.len() };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let extension = if is_dir {
                None
            } else {
                entry
                    .path()
                    .extension()
                    .map(|e| e.to_string_lossy().to_string())
            };

            let fe = FileEntry {
                name,
                path: file_path,
                size,
                is_dir,
                modified,
                extension,
            };

            if is_dir {
                dirs.push(fe);
            } else {
                files.push(fe);
            }
        }

        // Sort: dirs first (alphabetical), then files (alphabetical)
        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        dirs.extend(files);
        Ok(dirs)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn create_directory(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        fs::create_dir_all(&path).map_err(|e| format!("Failed to create directory: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn delete_files(paths: Vec<String>) -> Result<u32, String> {
    tokio::task::spawn_blocking(move || {
        let mut deleted = 0u32;
        for p in &paths {
            let path = Path::new(p);
            let result = if path.is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            };
            match result {
                Ok(()) => deleted += 1,
                Err(e) => eprintln!("Failed to delete {}: {}", p, e),
            }
        }
        Ok(deleted)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn rename_file(old_path: String, new_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        fs::rename(&old_path, &new_path)
            .map_err(|e| format!("Failed to rename {} -> {}: {}", old_path, new_path, e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn get_file_info(path: String) -> Result<FileInfo, String> {
    tokio::task::spawn_blocking(move || {
        let p = Path::new(&path);
        let metadata =
            fs::metadata(p).map_err(|e| format!("Failed to get file info: {}", e))?;
        let symlink_meta = fs::symlink_metadata(p).ok();
        let is_symlink = symlink_meta.map(|m| m.is_symlink()).unwrap_or(false);

        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let created = metadata
            .created()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let extension = p
            .extension()
            .map(|e| e.to_string_lossy().to_string());

        Ok(FileInfo {
            name,
            path: path.clone(),
            size: metadata.len(),
            is_dir: metadata.is_dir(),
            is_symlink,
            modified,
            created,
            readonly: metadata.permissions().readonly(),
            extension,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn get_drives() -> Result<Vec<DriveInfo>, String> {
    tokio::task::spawn_blocking(|| {
        let mut drives = Vec::new();

        #[cfg(target_os = "windows")]
        {
            // Check drive letters A-Z
            for letter in b'A'..=b'Z' {
                let drive_path = format!("{}:\\", letter as char);
                let path = Path::new(&drive_path);
                if path.exists() {
                    drives.push(DriveInfo {
                        path: drive_path,
                        label: format!("{}:", letter as char),
                        is_removable: false, // Basic detection
                    });
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            // Parse /etc/mtab or /proc/mounts
            if let Ok(content) = fs::read_to_string("/proc/mounts")
                .or_else(|_| fs::read_to_string("/etc/mtab"))
            {
                for line in content.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        let mount_point = parts[1];
                        // Skip virtual filesystems
                        if mount_point.starts_with("/proc")
                            || mount_point.starts_with("/sys")
                            || mount_point.starts_with("/dev")
                            || mount_point == "/run"
                        {
                            continue;
                        }
                        drives.push(DriveInfo {
                            path: mount_point.to_string(),
                            label: parts[0].to_string(),
                            is_removable: mount_point.contains("removable")
                                || mount_point.contains("media"),
                        });
                    }
                }
            }

            // Always include root
            if drives.is_empty() {
                drives.push(DriveInfo {
                    path: "/".to_string(),
                    label: "Root".to_string(),
                    is_removable: false,
                });
            }
        }

        Ok(drives)
    })
    .await
    .map_err(|e| e.to_string())?
}
