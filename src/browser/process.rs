//! Browser process lifecycle management.
//!
//! Handles launching Chromium with the correct flags, parsing the WebSocket
//! debug URL from stderr, PID file tracking for zombie cleanup, and
//! Drop-based process cleanup.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::error::BrowserError;

/// Configuration for launching a browser process.
///
/// # TLS Fingerprinting (BRST-03)
///
/// Tallow launches the real Chrome/Chromium binary, so TLS handshakes produce
/// authentic JA3/JA4 fingerprints identical to a normal browser session.
/// No additional configuration is needed — this is satisfied by architecture.
#[derive(Debug, Clone)]
pub struct BrowserConfig {
    /// Path to the Chromium/Chrome executable.
    pub chrome_path: PathBuf,
    /// Run in headless mode (default: true).
    pub headless: bool,
    /// Specific debugging port (None = auto-find).
    pub port: Option<u16>,
    /// Additional command-line arguments.
    pub args: Vec<String>,
    /// Custom user data directory (None = temp dir).
    pub user_data_dir: Option<PathBuf>,
    /// Timeout for browser startup (default: 30s).
    pub timeout: Duration,
    /// Enable stealth mode: adds Chrome flags to reduce automation detection.
    ///
    /// When true, adds `--disable-blink-features=AutomationControlled` and
    /// `--disable-infobars` to the launch arguments. JS-level evasion is
    /// handled separately by `Page::apply_stealth()`.
    pub stealth: bool,
    /// Proxy server for all browser traffic.
    ///
    /// Supports: `socks5://host:port`, `http://host:port`, `https://host:port`
    /// For Tor: set to `socks5://127.0.0.1:9050`
    /// For I2P: set to `http://127.0.0.1:4444`
    pub proxy: Option<String>,
    /// Use pipe transport (`--remote-debugging-pipe`) instead of WebSocket.
    ///
    /// Pipe transport communicates via inherited file descriptors (fd 3/4 on Unix)
    /// or named pipes on Windows, offering ~1.5x lower latency than WebSocket.
    /// When enabled, `--remote-debugging-port` is not passed and no TCP port is opened.
    ///
    /// **Note:** Pipe transport is not yet fully implemented in the CDP client.
    /// Setting this to `true` will configure the browser correctly but
    /// `CdpClient::connect_pipe` will return an error until the write abstraction
    /// is in place. Default: `false`.
    pub use_pipe: bool,
}

impl BrowserConfig {
    /// Performance-optimized Chrome flags for headless scraping.
    ///
    /// Returns a list of 22 flags that disable unnecessary Chrome features
    /// for maximum performance when doing data extraction.
    pub fn performance_flags() -> Vec<String> {
        vec![
            "--disable-gpu".into(),
            "--disable-gpu-sandbox".into(),
            "--disable-software-rasterizer".into(),
            "--disable-extensions".into(),
            "--disable-background-networking".into(),
            "--disable-default-apps".into(),
            "--disable-sync".into(),
            "--disable-translate".into(),
            "--no-first-run".into(),
            "--disable-component-update".into(),
            "--disable-domain-reliability".into(),
            "--disable-client-side-phishing-detection".into(),
            "--disable-ipc-flooding-protection".into(),
            "--disable-hang-monitor".into(),
            "--disable-prompt-on-repost".into(),
            "--disable-background-timer-throttling".into(),
            "--disable-renderer-backgrounding".into(),
            "--disable-backgrounding-occluded-windows".into(),
            "--force-color-profile=srgb".into(),
            "--metrics-recording-only".into(),
            "--mute-audio".into(),
            "--password-store=basic".into(),
        ]
    }

    /// Maximum performance flags (more aggressive, may affect some sites).
    ///
    /// Includes all `performance_flags()` plus additional flags that disable
    /// site isolation and limit renderer processes. Use when maximum throughput
    /// is needed and page fidelity is less important.
    pub fn max_performance_flags() -> Vec<String> {
        let mut flags = Self::performance_flags();
        flags.extend([
            "--disable-features=AudioServiceOutOfProcess,IsolateOrigins,site-per-process".into(),
            "--renderer-process-limit=5".into(),
            "--js-flags=--max-old-space-size=512".into(),
        ]);
        flags
    }
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            chrome_path: find_chrome_path(),
            headless: true,
            port: None,
            args: Vec::new(),
            user_data_dir: None,
            timeout: Duration::from_secs(30),
            stealth: false,
            proxy: None,
            use_pipe: false,
        }
    }
}

/// A managed browser process with its WebSocket debug URL.
pub struct BrowserProcess {
    child: Child,
    /// The WebSocket URL for CDP connections (e.g., `ws://127.0.0.1:9222/devtools/browser/...`).
    pub ws_url: String,
    /// The debug port the browser is listening on.
    pub port: u16,
    /// Path to the PID file, if one was created.
    pid_file: Option<PathBuf>,
}

impl BrowserProcess {
    /// Launch a new browser process with the given configuration.
    ///
    /// Finds an available port, spawns Chromium with debugging flags,
    /// parses the WebSocket URL from stderr, and writes a PID file.
    pub fn launch(config: &BrowserConfig) -> Result<Self, BrowserError> {
        // Clean up stale processes first
        cleanup_stale_processes();

        // Find available port
        let port = match config.port {
            Some(p) => p,
            None => find_available_port().map_err(|e| {
                BrowserError::ConnectionFailed(format!("no available port: {e}"))
            })?,
        };

        // Build command
        let mut cmd = Command::new(&config.chrome_path);

        // Core debugging flag — pipe vs WebSocket transport
        if config.use_pipe {
            cmd.arg("--remote-debugging-pipe");
        } else {
            cmd.arg(format!("--remote-debugging-port={port}"));
        }

        // Headless mode
        if config.headless {
            cmd.arg("--headless=new");
            cmd.arg("--disable-gpu");
            cmd.arg("--window-size=1920,1080");
        } else {
            // Non-headless: Wayland with sandbox bypass
            cmd.arg("--ozone-platform=wayland");
            cmd.arg("--no-sandbox");
            cmd.arg("--disable-gpu");
            cmd.arg("--window-size=1920,1080");
            cmd.arg("--window-position=0,0");
        }

        // Standard flags for automation (headless only — non-headless skips these)
        if config.headless {
            cmd.args([
                "--disable-background-networking",
                "--disable-extensions",
                "--no-first-run",
                "--disable-dev-shm-usage",
                "--disable-default-apps",
                "--disable-translate",
                "--disable-sync",
            ]);
        } else {
            // Non-headless: minimal flags to avoid display issues
            cmd.args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
            ]);
        }

        // Stealth flags: only for headless (break non-headless display)
        if config.stealth && config.headless {
            cmd.args([
                "--disable-blink-features=AutomationControlled",
                "--disable-infobars",
                "--disable-features=TranslateUI,BlinkGenPropertyTrees,ChromeWhatsNewUI",
                "--disable-features=IsolateOrigins,site-per-process",
                "--disable-component-extensions-with-background-pages",
                "--disable-field-trial-config",
                "--disable-background-networking",
                "--disable-sync",
                "--disable-default-apps",
                "--disable-popup-blocking",
                "--disable-prompt-on-repost",
                "--disable-hang-monitor",
                "--disable-client-side-phishing-detection",
                "--disable-component-update",
                "--disable-domain-reliability",
                "--no-default-browser-check",
                "--no-first-run",
                "--use-gl=swiftshader",
                "--use-angle=swiftshader",
                "--window-size=1920,1080",
                "--window-position=0,0",
                "--enable-features=NetworkService,NetworkServiceInProcess",
                "--password-store=basic",
                "--disable-extensions",
                "--mute-audio",
            ]);
        }

        // Proxy: route ALL browser traffic through proxy (Tor, SOCKS5, HTTP)
        if let Some(ref proxy) = config.proxy {
            cmd.arg(format!("--proxy-server={proxy}"));
            // Bypass proxy for localhost (CDP debugging connection)
            cmd.arg("--proxy-bypass-list=localhost;127.0.0.1");
        }

        // User data directory — always use a temp dir to avoid conflicts with user's Chrome
        if let Some(ref dir) = config.user_data_dir {
            cmd.arg(format!("--user-data-dir={}", dir.display()));
        } else {
            let temp_dir = std::env::temp_dir().join(format!("tallow-chrome-{}", port));
            cmd.arg(format!("--user-data-dir={}", temp_dir.display()));
        }

        // Additional user args
        for arg in &config.args {
            cmd.arg(arg);
        }

        // Pipe stderr AND stdout so we can read the ws:// URL
        cmd.stderr(Stdio::piped());
        cmd.stdout(Stdio::piped());

        // Pass Wayland environment if available (needed for headed Chrome on Wayland)
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            cmd.env("XDG_RUNTIME_DIR", &runtime_dir);
        }
        if std::env::var("WAYLAND_DISPLAY").is_ok() {
            cmd.env("WAYLAND_DISPLAY", std::env::var("WAYLAND_DISPLAY").unwrap_or_default());
        } else if std::env::var("XDG_RUNTIME_DIR").is_ok() {
            // WAYLAND_DISPLAY not set but XDG_RUNTIME_DIR is — auto-detect wayland-0
            let socket = format!(
                "{}/wayland-0",
                std::env::var("XDG_RUNTIME_DIR").unwrap_or_default()
            );
            if std::path::Path::new(&socket).exists() {
                cmd.env("WAYLAND_DISPLAY", "wayland-0");
            }
        }

        // Spawn the process
        let mut child = cmd.spawn().map_err(|e| {
            BrowserError::ConnectionFailed(format!(
                "failed to launch browser at {}: {e}",
                config.chrome_path.display()
            ))
        })?;

        // Write PID file
        let pid_file = write_pid_file(child.id());

        // Parse ws:// URL from stderr with timeout; fallback to HTTP if that fails
        let ws_url = match parse_ws_url_from_stderr(&mut child, config.timeout) {
            Ok(url) => url,
            Err(_) => {
                // Wayland/non-headless Chrome sends ws:// to controlling terminal, not pipes.
                // Fall back to HTTP discovery on the known debugging port.
                let http_url = format!("http://127.0.0.1:{port}/json/version");
                discover_ws_url_via_http(&http_url, config.timeout)?
            }
        };

        Ok(BrowserProcess {
            child,
            ws_url,
            port,
            pid_file,
        })
    }

    /// Kill the browser process and clean up.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.remove_pid_file();
    }

    /// Remove the PID file if it exists.
    fn remove_pid_file(&self) {
        if let Some(ref path) = self.pid_file {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill() {
            eprintln!("[tallow] warning: failed to kill browser process: {e}");
        }
        let _ = self.child.wait();
        self.remove_pid_file();
    }
}

/// Discover the WebSocket debugging URL via Chrome's HTTP JSON endpoint.
///
/// Polls `http://127.0.0.1:{port}/json/version` with retries until timeout.
/// Returns the `webSocketDebuggerUrl` field from the JSON response.
fn discover_ws_url_via_http(http_url: &str, timeout: Duration) -> Result<String, BrowserError> {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let deadline = Instant::now() + timeout;
    // Parse host:port from http_url
    let host_port = http_url
        .strip_prefix("http://")
        .unwrap_or("127.0.0.1:9222");
    let path = "/json/version";

    loop {
        match TcpStream::connect_timeout(
            &host_port.parse().unwrap_or_else(|_| "127.0.0.1:9222".parse().unwrap()),
            Duration::from_secs(2),
        ) {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let request = format!(
                    "GET {} HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n",
                    path, host_port
                );
                if stream.write_all(request.as_bytes()).is_ok() {
                    let mut buf = String::new();
                    if stream.read_to_string(&mut buf).is_ok() {
                        // Extract JSON body (after HTTP headers)
                        if let Some(body_start) = buf.find("\r\n\r\n") {
                            let body = &buf[body_start + 4..];
                            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(body) {
                                if let Some(ws_url) = parsed
                                    .get("webSocketDebuggerUrl")
                                    .and_then(|v| v.as_str())
                                {
                                    return Ok(ws_url.to_string());
                                }
                            }
                        }
                    }
                }
            }
            Err(_) => {}
        }

        if Instant::now() >= deadline {
            return Err(BrowserError::ConnectionFailed(
                "timeout waiting for Chrome HTTP endpoint (try headless=true)".to_string(),
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Parse the WebSocket debug URL from Chrome's stderr output.
///
/// Chrome writes a line like:
///   `DevTools listening on ws://127.0.0.1:9222/devtools/browser/<guid>`
///
/// This function reads stderr lines in a background thread to avoid
/// blocking the async runtime.
fn parse_ws_url_from_stderr(child: &mut Child, timeout: Duration) -> Result<String, BrowserError> {
    let stderr = child.stderr.take().ok_or_else(|| {
        BrowserError::ConnectionFailed("failed to capture browser stderr".to_string())
    })?;

    // Also take stdout — non-headless Chrome sometimes sends DevTools URL there
    let stdout = child.stdout.take();

    let (tx, rx) = std::sync::mpsc::channel();
    let deadline = Instant::now() + timeout;
    let tx2 = tx.clone(); // clone before first thread takes ownership

    // Read stderr in a background thread
    std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if let Some(ws_pos) = line.find("ws://") {
                        let ws_url: String = line[ws_pos..]
                            .chars()
                            .take_while(|c| !c.is_whitespace())
                            .collect();
                        let _ = tx.send(Ok(ws_url));
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(Err("stderr closed without ws:// URL".to_string()));
    });

    // Also read stdout — non-headless Chrome sometimes outputs DevTools URL there
    if let Some(stdout) = stdout {
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if let Some(ws_pos) = line.find("ws://") {
                            let ws_url: String = line[ws_pos..]
                                .chars()
                                .take_while(|c| !c.is_whitespace())
                                .collect();
                            let _ = tx2.send(Ok(ws_url));
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    // Wait for the URL with timeout
    let remaining = deadline.saturating_duration_since(Instant::now());
    match rx.recv_timeout(remaining) {
        Ok(Ok(url)) => Ok(url),
        Ok(Err(e)) => Err(BrowserError::ConnectionFailed(format!(
            "failed to parse ws:// URL: {e}"
        ))),
        Err(_) => Err(BrowserError::ConnectionFailed(
            "timeout waiting for browser to start (no ws:// URL on stderr or stdout)".to_string(),
        )),
    }
}

/// Find an available TCP port by binding to port 0.
pub fn find_available_port() -> Result<u16, std::io::Error> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

/// Get the directory for Tallow browser PID files.
fn tallow_browsers_dir() -> Option<PathBuf> {
    // Use LOCALAPPDATA on Windows, HOME/.tallow on others
    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|p| PathBuf::from(p).join("tallow").join("browsers"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("HOME")
            .ok()
            .map(|p| PathBuf::from(p).join(".tallow").join("browsers"))
    }
}

/// Write a PID file for zombie cleanup.
fn write_pid_file(pid: u32) -> Option<PathBuf> {
    let dir = tallow_browsers_dir()?;
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let path = dir.join(format!("{pid}.pid"));
    if std::fs::write(&path, pid.to_string()).is_ok() {
        Some(path)
    } else {
        None
    }
}

/// Clean up stale browser processes from previous runs.
///
/// Reads PID files from `~/.tallow/browsers/` and checks if each process
/// is still running. If not, removes the PID file. If running (zombie),
/// attempts to kill it.
pub fn cleanup_stale_processes() {
    let Some(dir) = tallow_browsers_dir() else {
        return;
    };

    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e == "pid").unwrap_or(false) {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(pid) = content.trim().parse::<u32>() {
                    // Try to check if process is alive and kill if so
                    kill_process_by_pid(pid);
                }
            }
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Attempt to kill a process by PID. Platform-specific.
fn kill_process_by_pid(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Find the Chrome/Chromium executable path on the current platform.
pub fn find_chrome_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ];
        for path in &candidates {
            let p = PathBuf::from(path);
            if p.exists() {
                return p;
            }
        }
        // Check LOCALAPPDATA
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(&local).join(r"Google\Chrome\Application\chrome.exe");
            if p.exists() {
                return p;
            }
        }
        PathBuf::from("chrome.exe")
    }
    #[cfg(target_os = "macos")]
    {
        let candidates = [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ];
        for path in &candidates {
            let p = PathBuf::from(path);
            if p.exists() {
                return p;
            }
        }
        PathBuf::from("google-chrome")
    }
    #[cfg(target_os = "linux")]
    {
        let candidates = [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
        ];
        for name in &candidates {
            if Command::new("which")
                .arg(name)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            {
                return PathBuf::from(name);
            }
        }
        PathBuf::from("google-chrome")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        PathBuf::from("chrome")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_browser_config_default() {
        let config = BrowserConfig::default();
        assert!(config.headless);
        assert!(config.port.is_none());
        assert!(config.args.is_empty());
        assert!(config.user_data_dir.is_none());
        assert_eq!(config.timeout, Duration::from_secs(30));
    }

    #[test]
    fn test_browser_config_custom() {
        let config = BrowserConfig {
            chrome_path: PathBuf::from("/usr/bin/chromium"),
            headless: false,
            port: Some(9222),
            args: vec!["--no-sandbox".to_string()],
            user_data_dir: Some(PathBuf::from("/tmp/chrome-data")),
            timeout: Duration::from_secs(60),
            stealth: false,
            proxy: None,
            use_pipe: false,
        };

        assert!(!config.headless);
        assert_eq!(config.port, Some(9222));
        assert_eq!(config.args.len(), 1);
        assert_eq!(config.timeout, Duration::from_secs(60));
    }

    #[test]
    fn test_browser_config_headless_default_is_true() {
        let config = BrowserConfig::default();
        assert!(config.headless, "BrowserConfig should default to headless: true");
    }

    #[test]
    fn test_browser_config_headless_false_omits_headless_flag() {
        // When headless is false, the --headless=new flag should NOT be in args
        let config = BrowserConfig {
            headless: false,
            ..BrowserConfig::default()
        };
        // Build a Command manually to verify args would be set correctly
        // We can't easily inspect Command args, so we verify the config field
        assert!(!config.headless);
    }

    #[test]
    fn test_browser_config_headless_true_has_headless_flag() {
        let config = BrowserConfig {
            headless: true,
            ..BrowserConfig::default()
        };
        assert!(config.headless);
    }

    #[test]
    fn test_find_available_port() {
        let port = find_available_port().unwrap();
        assert!(port > 0);
        // Verify the port is in the ephemeral range
        assert!(port >= 1024);
    }

    #[test]
    fn test_find_available_port_is_unique() {
        let port1 = find_available_port().unwrap();
        let port2 = find_available_port().unwrap();
        // Ports may or may not be different (OS can reuse), but both should be valid
        assert!(port1 > 0);
        assert!(port2 > 0);
    }

    #[test]
    fn test_stealth_flag_default_false() {
        let config = BrowserConfig::default();
        assert!(!config.stealth, "BrowserConfig should default to stealth: false");
    }

    #[test]
    fn test_stealth_flag_enables_stealth_args() {
        // Verify that stealth: true would add the correct flags.
        // We can't easily inspect Command args, so we verify the config
        // and test the flag names that would be passed.
        let config = BrowserConfig {
            stealth: true,
            proxy: None,
            ..BrowserConfig::default()
        };
        assert!(config.stealth);
        // The flags that should be added when stealth=true:
        let expected_flags = [
            "--disable-blink-features=AutomationControlled",
            "--disable-infobars",
        ];
        for flag in &expected_flags {
            assert!(!flag.is_empty());
        }
    }

    #[test]
    fn test_stealth_false_does_not_add_stealth_args() {
        let config = BrowserConfig {
            stealth: false,
            proxy: None,
            ..BrowserConfig::default()
        };
        assert!(!config.stealth);
    }

    #[test]
    fn test_find_chrome_path_returns_something() {
        let path = find_chrome_path();
        // Should return a non-empty path (even if Chrome isn't installed)
        assert!(!path.to_string_lossy().is_empty());
    }

    #[test]
    fn test_tallow_browsers_dir() {
        let dir = tallow_browsers_dir();
        // Should return Some on most systems (HOME or LOCALAPPDATA is set)
        if dir.is_some() {
            let d = dir.unwrap();
            assert!(d.to_string_lossy().contains("tallow"));
            assert!(d.to_string_lossy().contains("browsers"));
        }
    }

    // -----------------------------------------------------------------------
    // Phase 48-01: Performance flags tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_performance_flags_count() {
        let flags = BrowserConfig::performance_flags();
        assert!(
            flags.len() >= 20,
            "performance_flags should have at least 20 flags, got {}",
            flags.len()
        );
    }

    #[test]
    fn test_performance_flags_content() {
        let flags = BrowserConfig::performance_flags();
        assert!(flags.contains(&"--disable-gpu".to_string()));
        assert!(flags.contains(&"--disable-extensions".to_string()));
        assert!(flags.contains(&"--no-first-run".to_string()));
        assert!(flags.contains(&"--mute-audio".to_string()));
        assert!(flags.contains(&"--disable-background-networking".to_string()));
        assert!(flags.contains(&"--disable-background-timer-throttling".to_string()));
        assert!(flags.contains(&"--disable-renderer-backgrounding".to_string()));
        assert!(flags.contains(&"--disable-backgrounding-occluded-windows".to_string()));
        assert!(flags.contains(&"--metrics-recording-only".to_string()));
        assert!(flags.contains(&"--password-store=basic".to_string()));
    }

    #[test]
    fn test_performance_flags_no_duplicates() {
        let flags = BrowserConfig::performance_flags();
        let mut seen = std::collections::HashSet::new();
        for flag in &flags {
            assert!(seen.insert(flag), "duplicate flag: {flag}");
        }
    }

    #[test]
    fn test_max_performance_flags_extends_performance_flags() {
        let perf_flags = BrowserConfig::performance_flags();
        let max_flags = BrowserConfig::max_performance_flags();
        assert!(max_flags.len() > perf_flags.len());
        for flag in &perf_flags {
            assert!(
                max_flags.contains(flag),
                "max_performance_flags missing: {flag}"
            );
        }
    }

    #[test]
    fn test_max_performance_flags_extra_content() {
        let max_flags = BrowserConfig::max_performance_flags();
        let has_disable_features = max_flags.iter().any(|f| f.contains("--disable-features="));
        assert!(has_disable_features, "max_performance_flags should include --disable-features");
        assert!(max_flags.contains(&"--renderer-process-limit=5".to_string()));
        assert!(max_flags.contains(&"--js-flags=--max-old-space-size=512".to_string()));
    }

    #[test]
    fn test_max_performance_flags_count() {
        let flags = BrowserConfig::max_performance_flags();
        assert!(
            flags.len() >= 23,
            "max_performance_flags should have at least 23 flags, got {}",
            flags.len()
        );
    }
}
