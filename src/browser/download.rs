//! Chrome for Testing download, extraction, and version management.
//!
//! Provides managed Chromium binary downloads via the Chrome for Testing (CfT)
//! JSON API. Supports platform detection, version discovery, zip extraction,
//! installed version listing/removal, and auto-detection of system Chrome.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::browser::error::BrowserError;

// ── CfT JSON API Endpoints ─────────────────────────────────────────────────

const CFT_LAST_KNOWN_GOOD_URL: &str =
    "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json";

// ── Platform Detection ──────────────────────────────────────────────────────

/// Browser platform variants matching Chrome for Testing naming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserPlatform {
    Linux64,
    LinuxRiscV64,
    MacArm64,
    MacX64,
    Win32,
    Win64,
}

impl BrowserPlatform {
    /// Detect the current platform from `std::env::consts`.
    pub fn detect() -> Result<Self, BrowserError> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Ok(BrowserPlatform::Linux64),
            ("linux", "riscv64") => Ok(BrowserPlatform::LinuxRiscV64),
            ("macos", "aarch64") => Ok(BrowserPlatform::MacArm64),
            ("macos", "x86_64") => Ok(BrowserPlatform::MacX64),
            ("windows", "x86_64") => Ok(BrowserPlatform::Win64),
            ("windows", "x86") => Ok(BrowserPlatform::Win32),
            (os, arch) => Err(BrowserError::DownloadFailed(format!(
                "unsupported platform: {os}/{arch}"
            ))),
        }
    }

    /// Returns the CfT API platform string.
    ///
    /// RISC-V returns a sentinel value because Chrome for Testing does not
    /// ship RISC-V binaries. Callers that depend on this string to select a
    /// CfT download should check `is_cft_supported()` first.
    pub fn as_cft_str(&self) -> &'static str {
        match self {
            BrowserPlatform::Linux64 => "linux64",
            BrowserPlatform::LinuxRiscV64 => "linux-riscv64",
            BrowserPlatform::MacArm64 => "mac-arm64",
            BrowserPlatform::MacX64 => "mac-x64",
            BrowserPlatform::Win32 => "win32",
            BrowserPlatform::Win64 => "win64",
        }
    }

    /// Whether this platform has Chrome for Testing binaries available.
    ///
    /// Returns `false` for RISC-V — Google does not ship CfT binaries for
    /// RISC-V. On RISC-V, install Chromium from your distribution:
    ///   Debian/Ubuntu:  `sudo apt install chromium`
    ///   Fedora/openSUSE: `sudo dnf install chromium`
    ///   Arch Linux:     `sudo pacman -S chromium`
    pub fn is_cft_supported(&self) -> bool {
        !matches!(self, BrowserPlatform::LinuxRiscV64)
    }

    /// Returns a human-readable hint for platforms without CfT support.
    pub fn cft_unsupported_hint(&self) -> Option<&'static str> {
        match self {
            BrowserPlatform::LinuxRiscV64 => Some(
                "Chrome for Testing does not ship RISC-V binaries. \
                 Install Chromium from your distribution package manager:\n\
                 \n  Debian/Ubuntu:     sudo apt install chromium\
                 \n  Fedora/openSUSE:  sudo dnf install chromium\
                 \n  Arch Linux:       sudo pacman -S chromium\
                 \n\nThen pass the path with `--chrome-path /usr/bin/chromium`."
            ),
            _ => None,
        }
    }

    /// Returns the relative path to the chrome-headless-shell executable within
    /// the extracted zip archive.
    pub fn chrome_executable(&self) -> &'static str {
        match self {
            BrowserPlatform::Linux64 => {
                "chrome-headless-shell-linux64/chrome-headless-shell"
            }
            BrowserPlatform::LinuxRiscV64 => {
                // No managed install — must use system Chromium
                "chromium"
            }
            BrowserPlatform::MacArm64 => {
                "chrome-headless-shell-mac-arm64/chrome-headless-shell"
            }
            BrowserPlatform::MacX64 => {
                "chrome-headless-shell-mac-x64/chrome-headless-shell"
            }
            BrowserPlatform::Win32 => {
                "chrome-headless-shell-win32/chrome-headless-shell.exe"
            }
            BrowserPlatform::Win64 => {
                "chrome-headless-shell-win64/chrome-headless-shell.exe"
            }
        }
    }

    /// Returns the relative path to the full Chrome executable within the
    /// extracted zip archive.
    pub fn chrome_full_executable(&self) -> &'static str {
        match self {
            BrowserPlatform::Linux64 => "chrome-linux64/chrome",
            BrowserPlatform::LinuxRiscV64 => "chromium",
            BrowserPlatform::MacArm64 => {
                "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
            }
            BrowserPlatform::MacX64 => {
                "chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
            }
            BrowserPlatform::Win32 => "chrome-win32/chrome.exe",
            BrowserPlatform::Win64 => "chrome-win64/chrome.exe",
        }
    }
}

impl std::fmt::Display for BrowserPlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_cft_str())
    }
}

// ── CfT Version Info ────────────────────────────────────────────────────────

/// A download entry from the CfT JSON response.
#[derive(Debug, Clone)]
pub struct CfTDownload {
    pub platform: String,
    pub url: String,
}

/// Version info from the CfT JSON API.
#[derive(Debug, Clone)]
pub struct CfTVersionInfo {
    pub version: String,
    pub downloads_headless: Vec<CfTDownload>,
    pub downloads_chrome: Vec<CfTDownload>,
}

// ── Install Directory ───────────────────────────────────────────────────────

/// Returns the browser install directory: `<data_dir>/tallow/browsers/`.
/// Creates the directory if it does not exist.
pub fn browser_install_dir() -> Result<PathBuf, BrowserError> {
    let base = dirs::data_dir().ok_or_else(|| {
        BrowserError::DownloadFailed("cannot determine data directory".to_string())
    })?;
    let dir = base.join("tallow").join("browsers");
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| {
            BrowserError::DownloadFailed(format!(
                "cannot create browser directory {}: {e}",
                dir.display()
            ))
        })?;
    }
    Ok(dir)
}

// ── Version Discovery ───────────────────────────────────────────────────────

/// Fetches the latest stable Chrome for Testing version info from the CfT API.
pub fn fetch_latest_stable_version() -> Result<CfTVersionInfo, BrowserError> {
    let body: String = ureq::get(CFT_LAST_KNOWN_GOOD_URL)
        .call()
        .map_err(|e| BrowserError::DownloadFailed(format!("HTTP request failed: {e}")))?
        .into_body()
        .read_to_string()
        .map_err(|e| BrowserError::DownloadFailed(format!("failed to read response: {e}")))?;

    parse_cft_response(&body)
}

/// Parse a CfT last-known-good-versions JSON response.
pub fn parse_cft_response(json: &str) -> Result<CfTVersionInfo, BrowserError> {
    let root: serde_json::Value = serde_json::from_str(json)?;

    let stable = root
        .get("channels")
        .and_then(|c| c.get("Stable"))
        .ok_or_else(|| {
            BrowserError::DownloadFailed(
                "CfT response missing channels.Stable".to_string(),
            )
        })?;

    let version = stable
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            BrowserError::DownloadFailed("CfT response missing version".to_string())
        })?
        .to_string();

    let downloads_headless = parse_download_array(
        stable
            .get("downloads")
            .and_then(|d| d.get("chrome-headless-shell"))
            .and_then(|a| a.as_array()),
    );

    let downloads_chrome = parse_download_array(
        stable
            .get("downloads")
            .and_then(|d| d.get("chrome"))
            .and_then(|a| a.as_array()),
    );

    Ok(CfTVersionInfo {
        version,
        downloads_headless,
        downloads_chrome,
    })
}

fn parse_download_array(arr: Option<&Vec<serde_json::Value>>) -> Vec<CfTDownload> {
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|entry| {
            let platform = entry.get("platform")?.as_str()?.to_string();
            let url = entry.get("url")?.as_str()?.to_string();
            Some(CfTDownload { platform, url })
        })
        .collect()
}

/// Find the download URL for the given platform and variant.
pub fn find_download_url(
    info: &CfTVersionInfo,
    platform: &BrowserPlatform,
    full: bool,
) -> Result<String, BrowserError> {
    let cft_str = platform.as_cft_str();
    let downloads = if full {
        &info.downloads_chrome
    } else {
        &info.downloads_headless
    };
    let variant_name = if full {
        "chrome"
    } else {
        "chrome-headless-shell"
    };

    downloads
        .iter()
        .find(|d| d.platform == cft_str)
        .map(|d| d.url.clone())
        .ok_or_else(|| {
            BrowserError::DownloadFailed(format!(
                "no {variant_name} download found for platform {cft_str}"
            ))
        })
}

// ── Checksum Helpers ───────────────────────────────────────────────────────

/// Compute SHA-256 hex digest of the given bytes.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    result.iter().map(|b| format!("{b:02x}")).collect()
}

/// Try to fetch the expected SHA-256 checksum from `{url}.sha256`.
/// Returns `None` if the checksum file is not available.
fn fetch_sha256_checksum(url: &str) -> Option<String> {
    let checksum_url = format!("{url}.sha256");
    let resp = ureq::get(&checksum_url).call().ok()?;
    let body = resp.into_body().read_to_string().ok()?;
    // Checksum files may contain just the hash or "hash  filename"
    let hash = body.trim().split_whitespace().next()?;
    if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hash.to_lowercase())
    } else {
        None
    }
}

/// Store a BLAKE3 hash of the Chrome binary next to it as `checksum.blake3`.
///
/// Searches `install_dir` for a known Chrome executable name and writes
/// its BLAKE3 hex digest to a sibling `checksum.blake3` file.
fn store_blake3_checksum(install_dir: &Path) {
    // Candidate binary names within the extracted tree
    let candidates = [
        "chrome-headless-shell",
        "chrome-headless-shell.exe",
        "chrome",
        "chrome.exe",
        "Google Chrome for Testing",
    ];

    // Walk one level of subdirectories to find a binary
    let found = fs::read_dir(install_dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .flat_map(|subdir| {
            candidates.iter().filter_map(move |name| {
                let p = subdir.path().join(name);
                if p.exists() {
                    Some(p)
                } else {
                    None
                }
            })
        })
        .next();

    if let Some(binary_path) = found {
        match fs::read(&binary_path) {
            Ok(bytes) => {
                let hash = blake3::hash(&bytes);
                let checksum_path = binary_path.with_file_name("checksum.blake3");
                let content = format!(
                    "{}  {}\n",
                    hash.to_hex(),
                    binary_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                );
                if let Err(e) = fs::write(&checksum_path, content) {
                    eprintln!("Warning: could not write BLAKE3 checksum: {e}");
                } else {
                    eprintln!("BLAKE3 checksum stored at {}", checksum_path.display());
                }
            }
            Err(e) => {
                eprintln!("Warning: could not read binary for BLAKE3 hash: {e}");
            }
        }
    }
}

// ── Download and Extraction ─────────────────────────────────────────────────

/// Download a zip from `url` and extract it to `install_dir`.
/// Returns the path to the directory containing the extracted files.
pub fn download_browser(
    url: &str,
    install_dir: &Path,
) -> Result<(), BrowserError> {
    // Create install dir
    fs::create_dir_all(install_dir).map_err(|e| {
        BrowserError::DownloadFailed(format!(
            "cannot create directory {}: {e}",
            install_dir.display()
        ))
    })?;

    let tmp_zip = install_dir.with_extension("tmp.zip");

    // Download
    eprintln!("Downloading from {url}...");
    let mut reader = ureq::get(url)
        .call()
        .map_err(|e| BrowserError::DownloadFailed(format!("download failed: {e}")))?
        .into_body()
        .into_with_config()
        .limit(500_000_000) // 500 MB limit
        .reader();

    {
        let mut file = fs::File::create(&tmp_zip).map_err(|e| {
            BrowserError::DownloadFailed(format!(
                "cannot create temp file {}: {e}",
                tmp_zip.display()
            ))
        })?;

        let mut buf = vec![0u8; 8192];
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf).map_err(|e| {
                BrowserError::DownloadFailed(format!("download read error: {e}"))
            })?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| {
                BrowserError::DownloadFailed(format!("write error: {e}"))
            })?;
            total += n as u64;
        }
        eprintln!("Downloaded {:.1} MB", total as f64 / 1_048_576.0);
    }

    // SHA-256 verification
    {
        let zip_bytes = fs::read(&tmp_zip).map_err(|e| {
            BrowserError::DownloadFailed(format!("cannot read zip for checksum: {e}"))
        })?;
        let actual_hash = sha256_hex(&zip_bytes);
        eprintln!("SHA-256: {actual_hash}");

        match fetch_sha256_checksum(url) {
            Some(expected_hash) => {
                if actual_hash != expected_hash {
                    let _ = fs::remove_file(&tmp_zip);
                    return Err(BrowserError::ChecksumMismatch {
                        expected: expected_hash,
                        actual: actual_hash,
                        file: tmp_zip.display().to_string(),
                    });
                }
                eprintln!("SHA-256 checksum verified.");
            }
            None => {
                eprintln!(
                    "No remote SHA-256 checksum available; skipping verification."
                );
            }
        }
    }

    // Extract
    eprintln!("Extracting...");
    let zip_file = fs::File::open(&tmp_zip).map_err(|e| {
        BrowserError::DownloadFailed(format!(
            "cannot open zip {}: {e}",
            tmp_zip.display()
        ))
    })?;
    let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| {
        BrowserError::DownloadFailed(format!("invalid zip file: {e}"))
    })?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            BrowserError::DownloadFailed(format!("zip entry error: {e}"))
        })?;

        let out_path = match entry.enclosed_name() {
            Some(name) => install_dir.join(name),
            None => continue,
        };

        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| {
                BrowserError::DownloadFailed(format!(
                    "cannot create dir {}: {e}",
                    out_path.display()
                ))
            })?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    BrowserError::DownloadFailed(format!(
                        "cannot create dir {}: {e}",
                        parent.display()
                    ))
                })?;
            }
            let mut outfile = fs::File::create(&out_path).map_err(|e| {
                BrowserError::DownloadFailed(format!(
                    "cannot create file {}: {e}",
                    out_path.display()
                ))
            })?;
            std::io::copy(&mut entry, &mut outfile).map_err(|e| {
                BrowserError::DownloadFailed(format!("extraction error: {e}"))
            })?;

            // Set executable permission on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Some(mode) = entry.unix_mode() {
                    fs::set_permissions(&out_path, fs::Permissions::from_mode(mode))
                        .ok();
                }
            }
        }
    }

    // Clean up temp zip
    let _ = fs::remove_file(&tmp_zip);

    // Store BLAKE3 hash of extracted Chrome binary for future integrity checks.
    store_blake3_checksum(install_dir);

    eprintln!("Extraction complete.");
    Ok(())
}

// ── Version Management ──────────────────────────────────────────────────────

/// An installed browser version entry.
#[derive(Debug, Clone)]
pub struct InstalledVersion {
    pub version: String,
    pub path: PathBuf,
    pub variant: String,
    pub installed_at: String,
}

/// List all installed browser versions, sorted newest first.
pub fn list_installed() -> Result<Vec<InstalledVersion>, BrowserError> {
    let dir = browser_install_dir()?;
    let mut versions = Vec::new();

    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(versions), // No directory = no installs
    };

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.file_name().to_string_lossy().to_string();

        // Match directories like "chrome-headless-shell-<version>"
        // or "chrome-<version>" (version is the CfT release, e.g. 151.0.7922.173)
        let (variant, version) = if let Some(v) = name.strip_prefix("chrome-headless-shell-") {
            ("chrome-headless-shell".to_string(), v.to_string())
        } else if let Some(v) = name.strip_prefix("chrome-") {
            ("chrome".to_string(), v.to_string())
        } else {
            continue;
        };

        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        // Get modification time as a rough "installed_at"
        let installed_at = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .map(|t| {
                let elapsed = t
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                // Format as ISO-ish date
                let secs = elapsed.as_secs();
                let days = secs / 86400;
                let years = 1970 + days / 365;
                format!("{years}")
            })
            .unwrap_or_else(|| "unknown".to_string());

        versions.push(InstalledVersion {
            version,
            path,
            variant,
            installed_at,
        });
    }

    // Sort by version descending (newest first)
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(versions)
}

/// Remove an installed browser version by version string.
pub fn remove_version(version: &str) -> Result<(), BrowserError> {
    let dir = browser_install_dir()?;

    // Try both variant prefixes
    let candidates = [
        dir.join(format!("chrome-headless-shell-{version}")),
        dir.join(format!("chrome-{version}")),
    ];

    let mut removed = false;
    for candidate in &candidates {
        if candidate.exists() {
            fs::remove_dir_all(candidate).map_err(|e| {
                BrowserError::DownloadFailed(format!(
                    "cannot remove {}: {e}",
                    candidate.display()
                ))
            })?;
            removed = true;
        }
    }

    if !removed {
        return Err(BrowserError::DownloadFailed(format!(
            "no installed browser with version '{version}' found"
        )));
    }

    Ok(())
}

// ── Auto-Detection ──────────────────────────────────────────────────────────

/// Find an installed Chrome binary.
///
/// Search order:
/// 1. Managed installs under `~/.tallow/browsers/` (newest first)
/// 2. System Chrome at standard OS-specific locations
pub fn find_installed_chrome() -> Option<PathBuf> {
    // Check managed installs first
    if let Ok(versions) = list_installed() {
        for v in &versions {
            // Determine the executable within the managed directory
            let platform = BrowserPlatform::detect().ok()?;
            let exec_rel = if v.variant == "chrome-headless-shell" {
                platform.chrome_executable()
            } else {
                platform.chrome_full_executable()
            };
            let exec_path = v.path.join(exec_rel);
            if exec_path.exists() {
                return Some(exec_path);
            }
        }
    }

    // Check system Chrome locations
    find_system_chrome()
}

/// Find the installed binary for a given browser backend.
///
/// Dispatches to engine-specific discovery so a non-Chromium backend never
/// accidentally launches Chrome (which would fail to speak Juggler). Falls
/// back to [`find_installed_chrome`] for the Chromium backend.
pub fn find_browser_for_backend(
    backend: &crate::browser::process::BrowserBackend,
) -> Option<PathBuf> {
    use crate::browser::process::BrowserBackend;
    match backend {
        BrowserBackend::Chromium => find_installed_chrome(),
        BrowserBackend::Camoufox => find_camoufox(),
        BrowserBackend::Firefox => find_firefox(),
    }
}

/// Locate a Camoufox (Firefox-ESR stealth rebuild) binary.
///
/// Search order: `$CAMOUFOX_PATH`, managed install dir, then common system
/// paths and `$PATH` lookups for the `camoufox` / `camoufox-esr` executables.
pub fn find_camoufox() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CAMOUFOX_PATH") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    // Managed install location
    if let Some(dir) = managed_browser_dir() {
        let candidates = [
            dir.join("camoufox").join("camoufox"),
            dir.join("camoufox").join("camoufox-esr"),
            dir.join("camoufox"),
        ];
        if let Some(p) = candidates.into_iter().find(|p| p.exists()) {
            return Some(p);
        }
    }
    // Camoufox JS/Node installs: `camoufox-js`, the Camoufox npm package and
    // the Camofox server all unpack the real launcher under
    // `~/.cache/camoufox-node` (overridable with CAMOUFOX_INSTALL_DIR). The
    // managed dir and the Python package layout above do not cover it, so a
    // box with Camoufox installed but no `camoufox` shim on PATH silently fell
    // back to Chromium for `--tor`.
    let mut js_dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("CAMOUFOX_INSTALL_DIR") {
        js_dirs.push(PathBuf::from(d));
    }
    if let Some(home) = std::env::var_os("HOME") {
        js_dirs.push(PathBuf::from(&home).join(".cache/camoufox-node"));
        js_dirs.push(PathBuf::from(&home).join(".cache/camoufox-node/camoufox"));
    }
    for dir in js_dirs {
        for cand in ["camoufox-bin", "camoufox", "camoufox/camoufox", "camoufox-esr"] {
            let p = dir.join(cand);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    // Camoufox Python default install (~/.cache/camoufox/browsers/official/<ver>/camoufox).
    // This is the Juggler-enabled Firefox the Camoufox pip package fetches; prefer
    // it over stock firefox so Firefox-family backends actually speak Juggler.
    if let Some(home) = std::env::var_os("HOME") {
        let official = PathBuf::from(home).join(".cache/camoufox/browsers/official");
        if let Ok(entries) = std::fs::read_dir(&official) {
            for e in entries.flatten() {
                let b = e.path().join("camoufox");
                if b.is_file() {
                    return Some(b);
                }
            }
        }
    }
    // System / PATH lookup
    let sys = ["/usr/local/bin/camoufox", "/usr/bin/camoufox", "/opt/camoufox/camoufox"];
    sys.into_iter().map(PathBuf::from).find(|p| p.exists())
        .or_else(|| find_on_path(&["camoufox", "camoufox-esr"]))
}

/// Locate a stock Firefox binary (Firefox-family backend).
pub fn find_firefox() -> Option<PathBuf> {
    let sys: Vec<PathBuf> = if cfg!(target_os = "windows") {
        vec![PathBuf::from(
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
        )]
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from(
            "/Applications/Firefox.app/Contents/MacOS/firefox",
        )]
    } else {
        vec![
            PathBuf::from("/usr/bin/firefox"),
            PathBuf::from("/usr/bin/firefox-esr"),
            PathBuf::from("/snap/bin/firefox"),
            PathBuf::from("/opt/firefox/firefox"),
        ]
    };
    sys.into_iter().find(|p| p.exists()).or_else(|| find_on_path(&["firefox", "firefox-esr"]))
}

/// Look up an executable by name on `$PATH`.
fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in names {
            let p = dir.join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// The managed (self-hosted) browser install directory, if configured.
fn managed_browser_dir() -> Option<PathBuf> {
    use std::path::Path;
    let home = std::env::var_os("HOME")?;
    let dir = Path::new(&home).join(".tallow").join("browsers");
    dir.exists().then_some(dir)
}

/// Check standard system Chrome install locations.
fn find_system_chrome() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = if cfg!(target_os = "windows") {
        vec![
            PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            PathBuf::from(
                r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            ),
        ]
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from(
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        )]
    } else {
        // Linux (including RISC-V — uses distribution-provided Chromium)
        vec![
            PathBuf::from("/usr/bin/google-chrome"),
            PathBuf::from("/usr/bin/chromium-browser"),
            PathBuf::from("/usr/bin/chromium"),
            PathBuf::from("/usr/bin/chromium-browser-stable"),
        ]
    };

    candidates.into_iter().find(|p| p.exists())
}

// ── Public API ──────────────────────────────────────────────────────────────

/// Install Chrome for Testing (headless-shell by default, full Chrome with `full=true`).
///
/// Returns the path to the installed Chrome executable.
pub fn install_browser(full: bool) -> Result<PathBuf, BrowserError> {
    let platform = BrowserPlatform::detect()?;

    // RISC-V has no Chrome for Testing binaries — return a helpful error
    if !platform.is_cft_supported() {
        let hint = platform.cft_unsupported_hint().unwrap_or("No CfT binaries available for this platform.");
        return Err(BrowserError::DownloadFailed(hint.to_string()));
    }

    let variant = if full { "chrome" } else { "chrome-headless-shell" };

    eprintln!("Fetching latest stable Chrome for Testing version...");
    let info = fetch_latest_stable_version()?;
    eprintln!("Latest stable: Chrome {}", info.version);

    // Check if already installed
    let dir = browser_install_dir()?;
    let install_dir = dir.join(format!("{variant}-{}", info.version));
    let exec_rel = if full {
        platform.chrome_full_executable()
    } else {
        platform.chrome_executable()
    };
    let exec_path = install_dir.join(exec_rel);

    if exec_path.exists() {
        eprintln!("Chrome {} already installed at {}", info.version, exec_path.display());
        return Ok(exec_path);
    }

    // Find download URL
    let url = find_download_url(&info, &platform, full)?;

    // Download and extract
    download_browser(&url, &install_dir)?;

    // Verify the executable exists
    if !exec_path.exists() {
        return Err(BrowserError::DownloadFailed(format!(
            "extraction succeeded but executable not found at {}",
            exec_path.display()
        )));
    }

    eprintln!(
        "Chrome {} installed to {}",
        info.version,
        exec_path.display()
    );
    Ok(exec_path)
}

/// Ensure a browser binary is available, downloading one if necessary.
///
/// Search order:
/// 1. Managed installs under `~/.tallow/browsers/`
/// 2. System Chrome at standard locations
/// 3. Auto-download chrome-headless-shell (transparent first-use download)
///
/// This is the primary entry point for BrowserConfig when no explicit
/// `chrome_path` is set.
pub fn ensure_browser_available() -> Result<PathBuf, BrowserError> {
    if let Some(path) = find_installed_chrome() {
        return Ok(path);
    }

    eprintln!("No Chrome found. Downloading chrome-headless-shell...");
    install_browser(false)
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_detect_returns_valid() {
        // Should succeed on any supported CI/dev machine
        let platform = BrowserPlatform::detect();
        assert!(platform.is_ok(), "platform detection failed: {platform:?}");
    }

    #[test]
    fn test_as_cft_str_all_variants() {
        assert_eq!(BrowserPlatform::Linux64.as_cft_str(), "linux64");
        assert_eq!(BrowserPlatform::LinuxRiscV64.as_cft_str(), "linux-riscv64");
        assert_eq!(BrowserPlatform::MacArm64.as_cft_str(), "mac-arm64");
        assert_eq!(BrowserPlatform::MacX64.as_cft_str(), "mac-x64");
        assert_eq!(BrowserPlatform::Win32.as_cft_str(), "win32");
        assert_eq!(BrowserPlatform::Win64.as_cft_str(), "win64");
    }

    #[test]
    fn test_riscv_not_cft_supported() {
        assert!(!BrowserPlatform::LinuxRiscV64.is_cft_supported());
        assert!(BrowserPlatform::Linux64.is_cft_supported());
        assert!(BrowserPlatform::Win64.is_cft_supported());
        assert!(BrowserPlatform::MacArm64.is_cft_supported());
    }

    #[test]
    fn test_riscv_hint_contains_package_manager_instructions() {
        let hint = BrowserPlatform::LinuxRiscV64.cft_unsupported_hint();
        assert!(hint.is_some());
        let h = hint.unwrap();
        assert!(h.contains("RISC-V"));
        assert!(h.contains("apt") || h.contains("dnf") || h.contains("pacman"));
        assert!(h.contains("chromium"));
    }

    #[test]
    fn test_non_riscv_platforms_have_no_hint() {
        assert!(BrowserPlatform::Linux64.cft_unsupported_hint().is_none());
        assert!(BrowserPlatform::Win64.cft_unsupported_hint().is_none());
        assert!(BrowserPlatform::MacArm64.cft_unsupported_hint().is_none());
    }

    #[test]
    fn test_chrome_executable_all_variants() {
        assert_eq!(
            BrowserPlatform::Linux64.chrome_executable(),
            "chrome-headless-shell-linux64/chrome-headless-shell"
        );
        assert_eq!(
            BrowserPlatform::LinuxRiscV64.chrome_executable(),
            "chromium"
        );
        assert_eq!(
            BrowserPlatform::MacArm64.chrome_executable(),
            "chrome-headless-shell-mac-arm64/chrome-headless-shell"
        );
        assert_eq!(
            BrowserPlatform::MacX64.chrome_executable(),
            "chrome-headless-shell-mac-x64/chrome-headless-shell"
        );
        assert_eq!(
            BrowserPlatform::Win32.chrome_executable(),
            "chrome-headless-shell-win32/chrome-headless-shell.exe"
        );
        assert_eq!(
            BrowserPlatform::Win64.chrome_executable(),
            "chrome-headless-shell-win64/chrome-headless-shell.exe"
        );
    }

    #[test]
    fn test_chrome_full_executable_all_variants() {
        assert_eq!(
            BrowserPlatform::Linux64.chrome_full_executable(),
            "chrome-linux64/chrome"
        );
        assert!(BrowserPlatform::MacArm64
            .chrome_full_executable()
            .contains("Google Chrome for Testing"));
        assert!(BrowserPlatform::Win64
            .chrome_full_executable()
            .ends_with("chrome.exe"));
    }

    #[test]
    fn test_browser_install_dir_returns_path() {
        let dir = browser_install_dir();
        assert!(dir.is_ok(), "browser_install_dir failed: {dir:?}");
        let path = dir.unwrap();
        assert!(!path.as_os_str().is_empty());
        assert!(path.ends_with("browsers"));
    }

    #[test]
    fn test_parse_cft_response_fixture() {
        // Version-agnostic fixture: the version literal is only used to prove
        // the parser round-trips whatever version the CfT API reports. The
        // value mirrors the current stable channel (151.0.7922.173 at the
        // time of writing) but the test does not depend on it — update the
        // literal when the fixture is refreshed, nothing else changes.
        let fixture = r#"{
            "timestamp": "2026-03-01T00:00:00.000Z",
            "channels": {
                "Stable": {
                    "channel": "Stable",
                    "version": "151.0.7922.173",
                    "revision": "1440019",
                    "downloads": {
                        "chrome": [
                            { "platform": "linux64", "url": "https://storage.googleapis.com/chrome-for-testing-public/151.0.7922.173/linux64/chrome-linux64.zip" },
                            { "platform": "win64", "url": "https://storage.googleapis.com/chrome-for-testing-public/151.0.7922.173/win64/chrome-win64.zip" }
                        ],
                        "chrome-headless-shell": [
                            { "platform": "linux64", "url": "https://storage.googleapis.com/chrome-for-testing-public/151.0.7922.173/linux64/chrome-headless-shell-linux64.zip" },
                            { "platform": "win64", "url": "https://storage.googleapis.com/chrome-for-testing-public/151.0.7922.173/win64/chrome-headless-shell-win64.zip" },
                            { "platform": "mac-arm64", "url": "https://storage.googleapis.com/chrome-for-testing-public/151.0.7922.173/mac-arm64/chrome-headless-shell-mac-arm64.zip" }
                        ]
                    }
                }
            }
        }"#;

        let info = parse_cft_response(fixture).unwrap();
        assert_eq!(info.version, "151.0.7922.173");
        assert_eq!(info.downloads_headless.len(), 3);
        assert_eq!(info.downloads_chrome.len(), 2);

        // Verify we can find a specific platform
        let url = find_download_url(&info, &BrowserPlatform::Win64, false).unwrap();
        assert!(url.contains("chrome-headless-shell-win64.zip"));

        let url = find_download_url(&info, &BrowserPlatform::Linux64, true).unwrap();
        assert!(url.contains("chrome-linux64.zip"));
    }

    #[test]
    fn test_find_download_url_missing_platform() {
        let info = CfTVersionInfo {
            version: "151.0.0.0".to_string(),
            downloads_headless: vec![CfTDownload {
                platform: "linux64".to_string(),
                url: "https://example.com/linux.zip".to_string(),
            }],
            downloads_chrome: vec![],
        };

        // Win64 headless should fail (only linux64 available)
        let result = find_download_url(&info, &BrowserPlatform::Win64, false);
        assert!(result.is_err());

        // Full chrome should fail (no chrome downloads)
        let result = find_download_url(&info, &BrowserPlatform::Linux64, true);
        assert!(result.is_err());
    }

    #[test]
    fn test_ensure_browser_available_signature() {
        // Verify the function compiles with the correct signature.
        // We can't test actual download in unit tests, but we verify it returns
        // Result<PathBuf, BrowserError>.
        let _: fn() -> Result<PathBuf, BrowserError> = ensure_browser_available;
    }

    #[test]
    fn test_platform_display() {
        let p = BrowserPlatform::Win64;
        assert_eq!(format!("{p}"), "win64");
    }

    #[test]
    fn test_list_installed_empty() {
        // Should return Ok with possibly empty vec (no crash)
        let result = list_installed();
        assert!(result.is_ok());
    }

    #[test]
    fn test_remove_version_nonexistent() {
        let result = remove_version("99.99.9999.99");
        assert!(result.is_err());
    }

    #[test]
    fn verify_sha256_correct_hash() {
        // SHA-256 of "hello world" is well-known
        let data = b"hello world";
        let hash = sha256_hex(data);
        assert_eq!(
            hash,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }

    #[test]
    fn verify_sha256_mismatch_detected() {
        let data = b"hello world";
        let hash = sha256_hex(data);
        let wrong = "0000000000000000000000000000000000000000000000000000000000000000";
        assert_ne!(hash, wrong, "SHA-256 should not match a bogus hash");
    }

    #[test]
    fn test_find_browser_dispatches_by_backend() {
        use crate::browser::process::BrowserBackend;
        // Chromium dispatch must resolve (system Chrome or PATH chrome), never panic
        let _ = find_browser_for_backend(&BrowserBackend::Chromium);
        // Firefox-family dispatch must never fall through to a Chrome binary.
        // find_camoufox() only returns a path under camoufox-specific names, so
        // whatever it returns is legitimately a Camoufox (never Chrome).
        if let Some(path) = find_browser_for_backend(&BrowserBackend::Camoufox) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            assert!(
                name.contains("camoufox"),
                "Camoufox backend must resolve to a camoufox binary, got {name}"
            );
        }
    }

    #[test]
    fn test_find_on_path_honors_path() {
        // Build a temp dir, drop a fake executable in it, and confirm find_on_path
        // locates it when that dir is prepended to PATH.
        let tmp = std::env::temp_dir().join(format!("tallow-dl-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).ok();
        let fake = tmp.join("fake-browser-xyz");
        std::fs::write(&fake, b"#!/bin/sh\n").ok();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).ok();
        }
        let found = {
            let old = std::env::var_os("PATH").unwrap_or_default();
            let combined = format!("{}:{}", tmp.display(), old.to_string_lossy());
            // SAFETY: single-threaded test; restoring PATH before returning.
            unsafe { std::env::set_var("PATH", &combined) };
            let r = find_on_path(&["fake-browser-xyz"]);
            unsafe { std::env::set_var("PATH", &old) };
            r
        };
        let _ = std::fs::remove_dir_all(&tmp);
        assert_eq!(found, Some(fake));
    }
}
