use serde::Serialize;
use specta::Type;
use std::fs;
use std::path::Path;

/// Run a command with no visible console window on Windows.
#[cfg(target_os = "windows")]
fn silent_cmd(cmd: &str, args: &[&str]) -> Result<std::process::Output, std::io::Error> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    std::process::Command::new(cmd)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

#[cfg(not(target_os = "windows"))]
fn silent_cmd(cmd: &str, args: &[&str]) -> Result<std::process::Output, std::io::Error> {
    std::process::Command::new(cmd).args(args).output()
}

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
    pub is_network: bool,
    pub drive_type: String,
}

#[tauri::command]
#[specta::specta]
pub async fn list_directory(path: String) -> Result<Vec<FileEntry>, String> {
    // Use a timeout for network paths to prevent UI freeze
    let is_network = path.starts_with("\\\\") || path.starts_with("//");
    let timeout_secs = if is_network { 10 } else { 30 };

    let handle = tokio::task::spawn_blocking(move || {
        let dir = Path::new(&path);

        // Quick existence check with timeout awareness
        // For network paths, skip is_dir() check (it can block for 30s+)
        if !is_network && !dir.is_dir() {
            return Err(format!("Not a directory: {}", path));
        }

        let mut dirs = Vec::new();
        let mut files = Vec::new();
        let max_entries = if is_network { 5000 } else { 50000 }; // Limit for network shares
        let mut count = 0;

        let entries = fs::read_dir(dir).map_err(|e| {
            if is_network {
                format!("Cannot access network path: {} — check connection and permissions", e)
            } else {
                format!("Failed to read directory: {}", e)
            }
        })?;

        for entry in entries {
            if count >= max_entries {
                eprintln!("Truncated listing at {} entries for {}", max_entries, path);
                break;
            }
            count += 1;

            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("Skipping entry: {}", e);
                    continue;
                }
            };

            // For network paths, use symlink_metadata (faster, doesn't follow links)
            let metadata = if is_network {
                match fs::symlink_metadata(entry.path()) {
                    Ok(m) => m,
                    Err(_) => continue,
                }
            } else {
                match entry.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                }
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
    });

    // Wrap in timeout — network paths get 10s, local gets 30s
    match tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs),
        handle,
    ).await {
        Ok(Ok(result)) => result,
        Ok(Err(e)) => Err(format!("Task failed: {}", e)),
        Err(_) => Err(format!(
            "Timed out after {}s reading {} — the path may be unreachable or contain too many files",
            timeout_secs, if is_network { "network share" } else { "directory" }
        )),
    }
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
            // Use GetLogicalDrives + GetDriveTypeW for proper drive detection
            

            // GetLogicalDrives returns a bitmask of available drives
            let bitmask = unsafe { windows_drive_bitmask() };

            for i in 0..26u32 {
                if bitmask & (1 << i) != 0 {
                    let letter = (b'A' + i as u8) as char;
                    let drive_path = format!("{}:\\", letter);
                    let drive_type = get_windows_drive_type(&drive_path);

                    let (is_removable, is_network, type_str) = match drive_type {
                        2 => (true, false, "removable"),   // DRIVE_REMOVABLE
                        3 => (false, false, "fixed"),      // DRIVE_FIXED
                        4 => (false, true, "network"),     // DRIVE_REMOTE
                        5 => (true, false, "cdrom"),       // DRIVE_CDROM
                        6 => (false, false, "ramdisk"),    // DRIVE_RAMDISK
                        _ => (false, false, "unknown"),
                    };

                    // Get volume label
                    let label = get_volume_label(&drive_path)
                        .unwrap_or_else(|| format!("{}:", letter));

                    drives.push(DriveInfo {
                        path: drive_path,
                        label,
                        is_removable,
                        is_network,
                        drive_type: type_str.to_string(),
                    });
                }
            }

            // Detect mapped network connections via `net use`
            if let Ok(output) = silent_cmd("net", &["use"]) {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    // Lines like: OK    Z:    \\192.168.1.100\docker    Microsoft Windows Network
                    // or:         OK           \\192.168.1.100\share     ...
                    if parts.len() >= 3 {
                        let unc = parts.iter().find(|p| p.starts_with("\\\\"));
                        if let Some(unc_path) = unc {
                            // Check if this UNC path is already mapped to a drive letter
                            let already_mapped = parts.iter().any(|p| {
                                p.len() == 2 && p.ends_with(':') && p.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                            });
                            if !already_mapped {
                                // Unmapped network share — add it
                                let unc_str = unc_path.to_string();
                                if !drives.iter().any(|d| d.path == unc_str) {
                                    let share_name = unc_str
                                        .rsplit('\\')
                                        .next()
                                        .unwrap_or(&unc_str);
                                    drives.push(DriveInfo {
                                        path: unc_str.clone(),
                                        label: share_name.to_string(),
                                        is_removable: false,
                                        is_network: true,
                                        drive_type: "network".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }

            // Scan HKCU\Network for persistent mapped drives that might be disconnected
            if let Ok(output) = silent_cmd("reg", &["query", r"HKCU\Network", "/s"]) {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("RemotePath") {
                        if let Some(unc) = trimmed.split_whitespace().last() {
                            if unc.starts_with("\\\\") && !drives.iter().any(|d| d.path == unc) {
                                let share_name = unc.rsplit('\\').next().unwrap_or(unc);
                                drives.push(DriveInfo {
                                    path: unc.to_string(),
                                    label: format!("{} (disconnected)", share_name),
                                    is_removable: false,
                                    is_network: true,
                                    drive_type: "network".to_string(),
                                });
                            }
                        }
                    }
                }
            }

            // Scan Explorer MountPoints2 for recently-accessed UNC paths
            // These are stored as ##server#share format under MountPoints2
            if let Ok(output) = silent_cmd("reg", &["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\MountPoints2"]) {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    // Lines like: HKCU\...\MountPoints2\##192.168.1.100#share
                    if let Some(key) = trimmed.rsplit('\\').next() {
                        if key.starts_with("##") {
                            // Convert ##server#share to \\server\share
                            let unc = key.replace('#', "\\");
                            if !drives.iter().any(|d| d.path == unc) {
                                // Extract a friendly label from the path
                                let parts: Vec<&str> = unc.split('\\').filter(|s| !s.is_empty()).collect();
                                let label = if parts.len() >= 2 {
                                    format!("{}\\{}", parts[0], parts[1])
                                } else if !parts.is_empty() {
                                    parts[0].to_string()
                                } else {
                                    unc.clone()
                                };
                                // Check if reachable (quick test)
                                // Don't check reachability — it blocks for 30s+ on offline NAS
                                let reachable = true; // assume reachable, fail on access
                                drives.push(DriveInfo {
                                    path: unc,
                                    label: if reachable {
                                        label
                                    } else {
                                        format!("{} (offline)", label)
                                    },
                                    is_removable: false,
                                    is_network: true,
                                    drive_type: "network".to_string(),
                                });
                            }
                        }
                    }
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
                    if parts.len() >= 3 {
                        let device = parts[0];
                        let mount_point = parts[1];
                        let fs_type = parts[2];
                        // Skip virtual filesystems
                        if mount_point.starts_with("/proc")
                            || mount_point.starts_with("/sys")
                            || mount_point.starts_with("/dev/pts")
                            || mount_point == "/run"
                            || fs_type == "devtmpfs"
                            || fs_type == "sysfs"
                            || fs_type == "proc"
                            || fs_type == "tmpfs"
                        {
                            continue;
                        }
                        let is_network = fs_type == "nfs" || fs_type == "nfs4"
                            || fs_type == "cifs" || fs_type == "smbfs"
                            || fs_type == "fuse.sshfs" || device.contains("://");
                        let is_removable = mount_point.contains("media")
                            || mount_point.contains("removable");
                        drives.push(DriveInfo {
                            path: mount_point.to_string(),
                            label: device.to_string(),
                            is_removable,
                            is_network,
                            drive_type: fs_type.to_string(),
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
                    is_network: false,
                    drive_type: "fixed".to_string(),
                });
            }
        }

        Ok(drives)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Windows drive detection helpers ──────────────────────────────────

#[cfg(target_os = "windows")]
unsafe fn windows_drive_bitmask() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    unsafe { GetLogicalDrives() }
}

#[cfg(target_os = "windows")]
fn get_windows_drive_type(path: &str) -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeA(lpRootPathName: *const u8) -> u32;
    }
    let c_path = format!("{}\0", path);
    unsafe { GetDriveTypeA(c_path.as_ptr()) }
}

#[cfg(target_os = "windows")]
fn get_volume_label(drive_path: &str) -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetVolumeInformationA(
            lpRootPathName: *const u8,
            lpVolumeNameBuffer: *mut u8,
            nVolumeNameSize: u32,
            lpVolumeSerialNumber: *mut u32,
            lpMaximumComponentLength: *mut u32,
            lpFileSystemFlags: *mut u32,
            lpFileSystemNameBuffer: *mut u8,
            nFileSystemNameSize: u32,
        ) -> i32;
    }
    let c_path = format!("{}\0", drive_path);
    let mut name_buf = [0u8; 256];
    let mut serial = 0u32;
    let mut max_comp = 0u32;
    let mut flags = 0u32;
    let mut fs_buf = [0u8; 64];
    let ok = unsafe {
        GetVolumeInformationA(
            c_path.as_ptr(),
            name_buf.as_mut_ptr(),
            name_buf.len() as u32,
            &mut serial,
            &mut max_comp,
            &mut flags,
            fs_buf.as_mut_ptr(),
            fs_buf.len() as u32,
        )
    };
    if ok != 0 {
        let label = name_buf.iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect::<String>();
        let letter = drive_path.chars().next().unwrap_or('?');
        if label.is_empty() {
            Some(format!("{}:", letter))
        } else {
            Some(format!("{} ({}:)", label, letter))
        }
    } else {
        None
    }
}
