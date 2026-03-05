use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use crate::pkg::archive::{ArchiveMetadata, extract_archive};
use crate::pkg::lockfile::Lockfile;

/// Content-addressed global package cache.
///
/// Stores packages by BLAKE3 content hash with 2-character prefix sharding.
#[derive(Debug, Clone)]
pub struct GlobalCache {
    root: PathBuf,
}

impl GlobalCache {
    /// Create a cache at the platform-default location.
    ///
    /// - Unix: `~/.nixe/cache/packages/`
    /// - Windows: `%LOCALAPPDATA%/nixe/cache/packages/`
    pub fn default_location() -> Self {
        let base = if cfg!(windows) {
            dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."))
        } else {
            dirs::home_dir()
                .map(|h| h.join(".nixe"))
                .unwrap_or_else(|| PathBuf::from(".nixe"))
        };

        let root = if cfg!(windows) {
            base.join("nixe").join("cache").join("packages")
        } else {
            base.join("cache").join("packages")
        };

        Self { root }
    }

    /// Create a cache at a custom root path (for testing).
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Get the cache path for a given content hash.
    /// Uses 2-character prefix sharding: `{root}/{hash[0..2]}/{hash}/`
    pub fn cache_path(&self, content_hash: &str) -> PathBuf {
        let prefix = &content_hash[..2.min(content_hash.len())];
        self.root.join(prefix).join(content_hash)
    }

    /// Check if a package is already cached.
    pub fn is_cached(&self, content_hash: &str) -> bool {
        self.cache_path(content_hash).exists()
    }

    /// Store package contents in the cache by content hash.
    ///
    /// Idempotent: if already cached, returns existing path without copying.
    pub fn store_package(&self, content_hash: &str, source_dir: &Path) -> Result<PathBuf> {
        let dest = self.cache_path(content_hash);
        if dest.exists() {
            return Ok(dest);
        }

        fs::create_dir_all(&dest)
            .with_context(|| format!("failed to create cache dir {}", dest.display()))?;

        copy_dir_recursive(source_dir, &dest)
            .with_context(|| format!("failed to copy package to cache {}", dest.display()))?;

        Ok(dest)
    }

    /// Extract an archive and store it in the cache.
    ///
    /// Returns the cache path and archive metadata.
    pub fn store_from_archive(&self, archive_path: &Path) -> Result<(PathBuf, ArchiveMetadata)> {
        let temp_dir = tempfile::tempdir()
            .context("failed to create temp directory for archive extraction")?;

        let metadata = extract_archive(archive_path, temp_dir.path())?;

        let cache_path = self.store_package(&metadata.content_hash, temp_dir.path())?;

        Ok((cache_path, metadata))
    }

    /// Link a cached package into a project's nixe_modules/ directory.
    ///
    /// On Unix: creates a symlink.
    /// On Windows: creates a directory junction (falls back from symlink_dir).
    pub fn link_to_project(
        &self,
        content_hash: &str,
        pkg_name: &str,
        project_dir: &Path,
    ) -> Result<()> {
        let cache_path = self.cache_path(content_hash);
        if !cache_path.exists() {
            anyhow::bail!(
                "package not in cache: {} (hash: {})",
                pkg_name,
                content_hash
            );
        }

        let modules_dir = project_dir.join("nixe_modules");
        fs::create_dir_all(&modules_dir)
            .context("failed to create nixe_modules directory")?;

        let target = modules_dir.join(pkg_name);

        // Remove existing link/dir if present
        if target.exists() || target.symlink_metadata().is_ok() {
            #[cfg(windows)]
            {
                // On Windows, junctions appear as dirs
                if target.is_dir() {
                    // Try removing as junction first, then as dir
                    let _ = fs::remove_dir(&target);
                }
            }
            #[cfg(unix)]
            {
                let _ = fs::remove_file(&target);
                let _ = fs::remove_dir(&target);
            }
        }

        // Create link
        create_dir_link(&cache_path, &target)
            .with_context(|| {
                format!(
                    "failed to link {} -> {}",
                    target.display(),
                    cache_path.display()
                )
            })?;

        Ok(())
    }

    /// Link all packages from a lockfile into a project's nixe_modules/.
    pub fn link_all(&self, lockfile: &Lockfile, project_dir: &Path) -> Result<()> {
        #[cfg(windows)]
        {
            self.link_all_batch(lockfile, project_dir)?;
        }
        #[cfg(not(windows))]
        {
            for (name, pkg) in &lockfile.packages {
                self.link_to_project(&pkg.content_hash, name, project_dir)?;
            }
        }
        Ok(())
    }

    /// Batch link all packages on Windows using a single cmd script.
    ///
    /// Instead of spawning one `cmd /C mklink /J` per package (50 processes for 50 deps),
    /// this writes a temporary .bat script with all mklink commands and runs it once.
    #[cfg(windows)]
    fn link_all_batch(&self, lockfile: &Lockfile, project_dir: &Path) -> Result<()> {
        let modules_dir = project_dir.join("nixe_modules");
        fs::create_dir_all(&modules_dir)
            .context("failed to create nixe_modules directory")?;

        // First try symlink_dir for all (works with Developer Mode)
        let mut junction_needed: Vec<(String, PathBuf, PathBuf)> = Vec::new();

        for (name, pkg) in &lockfile.packages {
            let cache_path = self.cache_path(&pkg.content_hash);
            if !cache_path.exists() {
                anyhow::bail!(
                    "package not in cache: {} (hash: {})",
                    name,
                    pkg.content_hash
                );
            }

            let target = modules_dir.join(name);

            // Remove existing link/dir if present
            if target.exists() || target.symlink_metadata().is_ok() {
                if target.is_dir() {
                    let _ = fs::remove_dir(&target);
                }
            }

            // Try symlink_dir first
            match std::os::windows::fs::symlink_dir(&cache_path, &target) {
                Ok(()) => continue, // success, no junction needed
                Err(_) => {
                    junction_needed.push((name.clone(), cache_path, target));
                }
            }
        }

        if junction_needed.is_empty() {
            return Ok(());
        }

        // Batch all junction creations into one cmd script
        let script_path = project_dir.join("__nixe_link.bat");
        let mut script = String::from("@echo off\r\n");
        for (_, source, target) in &junction_needed {
            script.push_str(&format!(
                "mklink /J \"{}\" \"{}\"\r\n",
                target.to_string_lossy(),
                source.to_string_lossy()
            ));
        }
        fs::write(&script_path, &script)
            .context("failed to write junction batch script")?;

        let status = std::process::Command::new("cmd")
            .args(["/C", &script_path.to_string_lossy()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .context("failed to run junction batch script")?;

        // Clean up script
        let _ = fs::remove_file(&script_path);

        if !status.success() {
            // Fall back to individual link_to_project for better error reporting
            for (name, _, _) in &junction_needed {
                if let Some(pkg) = lockfile.packages.get(name) {
                    self.link_to_project(&pkg.content_hash, name, project_dir)?;
                }
            }
        }

        Ok(())
    }
}

/// Create a directory link (symlink on Unix, junction on Windows).
#[cfg(unix)]
fn create_dir_link(source: &Path, target: &Path) -> Result<()> {
    std::os::unix::fs::symlink(source, target)
        .with_context(|| format!("symlink failed: {} -> {}", target.display(), source.display()))
}

#[cfg(windows)]
fn create_dir_link(source: &Path, target: &Path) -> Result<()> {
    // Try symlink_dir first (requires Developer Mode or admin)
    match std::os::windows::fs::symlink_dir(source, target) {
        Ok(()) => return Ok(()),
        Err(_) => {
            // Fall back to directory junction via cmd mklink /J
            let status = std::process::Command::new("cmd")
                .args([
                    "/C",
                    "mklink",
                    "/J",
                    &target.to_string_lossy(),
                    &source.to_string_lossy(),
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .context("failed to run cmd mklink /J")?;

            if status.success() {
                Ok(())
            } else {
                anyhow::bail!(
                    "failed to create junction {} -> {} (try enabling Developer Mode)",
                    target.display(),
                    source.display()
                )
            }
        }
    }
}

/// Recursively copy a directory's contents.
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            fs::create_dir_all(&dst_path)?;
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}
