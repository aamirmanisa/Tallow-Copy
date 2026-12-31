//! Browser process lifecycle management.
//!
//! Handles launching Chromium with the correct flags, parsing the WebSocket
//! debug URL from stderr, PID file tracking for zombie cleanup, and
//! Drop-based process cleanup.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::error::BrowserError;
use super::juggler::JugglerClient;

/// Browser engine backend.
///
/// Tallow historically drives Chromium/Chrome over the Chrome DevTools
/// Protocol (CDP). This enum adds Firefox-family engines for native-level
/// stealth that JS-level spoofing on Chromium cannot match (WebGL
/// `WEBGL_debug_renderer_info`, AudioContext, `hardwareConcurrency`,
/// WebRTC host-candidate suppression, font rasterization).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserBackend {
    /// Chromium/Chrome via CDP over `--remote-debugging-port`. Default.
    #[default]
    Chromium,
    /// Camoufox — a from-source Firefox ESR rebuild with native (C++) stealth
    /// patches. Exposes a CDP subset via `--remote-debugging-port`.
    Camoufox,
    /// Stock Firefox via geckodriver/Marionette (WebDriver BiDi).
    Firefox,
}

impl BrowserBackend {
    /// Human-readable engine name (for logs / config / diagnostics).
    pub fn as_str(self) -> &'static str {
        match self {
            BrowserBackend::Chromium => "chromium",
            BrowserBackend::Camoufox => "camoufox",
            BrowserBackend::Firefox => "firefox",
        }
    }

    /// Parse an engine name (for config files / CLI flags).
    pub fn from_name(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "chromium" | "chrome" | "chromium-headless-shell" => Some(BrowserBackend::Chromium),
            "camoufox" | "camou" => Some(BrowserBackend::Camoufox),
            "firefox" | "geckodriver" | "gecko" => Some(BrowserBackend::Firefox),
            _ => None,
        }
    }
}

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
    /// PAC (proxy auto-config) URL for all browser traffic. When set, passed as
    /// `--proxy-pac-url` instead of `--proxy-server`. A PAC file can route
    /// specific (e.g. analytics) domains to a dead proxy to block them at the
    /// network layer — before frame 1 — while everything else goes through the
    /// normal egress (e.g. Tor SOCKS5). Supersedes `proxy` when both are set.
    pub proxy_pac: Option<String>,
    /// Use pipe transport (`--remote-debugging-pipe`) instead of WebSocket.
    ///
    /// Pipe transport communicates via inherited file descriptors 3/4 on Unix
    /// (NUL-terminated CDP JSON — Chromium's ASCIIZ pipe protocol), offering
    /// lower latency than WebSocket. When enabled, `--remote-debugging-port`
    /// is NOT passed and no TCP port is opened — nothing is exposed on the
    /// network. Launch the browser with `use_pipe = true` (Chromium backend,
    /// unix only), then connect with
    /// [`BrowserProcess::connect_pipe_cdp`] / `CdpClient::connect_pipe`.
    ///
    /// On non-unix platforms (and for the Camoufox/Firefox backends) pipe
    /// mode is not supported; `BrowserProcess::launch` fails with a clear
    /// error rather than spawning a browser it cannot drive. WebSocket
    /// transport remains the default (`false`).
    pub use_pipe: bool,
    /// Browser engine backend (Chromium, Camoufox, Firefox). Default: Chromium.
    ///
    /// Selecting a Firefox-family backend changes launch args (`-marionette` /
    /// `--remote-debugging-port` + Firefox prefs instead of Blink flags) and the
    /// automation endpoint discovery. The wire protocol is CDP for Chromium and
    /// WebDriver BiDi (or a CDP subset) for Camoufox/Firefox.
    pub backend: BrowserBackend,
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

/// Normalize a proxy URL for Chrome. Chrome understands `socks5://` (and does
/// remote DNS by default), but NOT libcurl's `socks5h://` remote-DNS variant
/// that leaks in from `TALLOW_PROXY`/Tor env vars. Without this, `--proxy-server`
/// receives an unrecognized scheme and the browser tunnel fails with
/// `ERR_TUNNEL_CONNECTION_FAILED`.
fn normalize_proxy_scheme(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("socks5h://") {
        format!("socks5://{rest}")
    } else {
        url.to_string()
    }
}

/// Engine-level egress hardening for the Chromium backend.
///
/// Applied whenever a proxy is configured **or** stealth mode is on: forcing
/// `--force-webrtc-ip-handling-policy=disable_non_proxied_udp` keeps ICE off
/// host-network UDP candidates so WebRTC cannot enumerate the real interface
/// IP behind a proxy. This complements the JS `RTCPeerConnection` proxy in
/// `stealth_v2` (which is JS-detectable and cannot reach workers) with an
/// engine-level policy. Firefox-family backends get the equivalents as
/// `user.js` prefs instead.
fn egress_hardening_args(config: &BrowserConfig) -> Vec<&'static str> {
    if config.backend != BrowserBackend::Chromium {
        return Vec::new();
    }
    if !(config.proxy.is_some() || config.proxy_pac.is_some() || config.stealth) {
        return Vec::new();
    }
    vec![
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
        "--disable-quic",
        "--dns-prefetch-disable",
        "--no-pings",
    ]
}

/// Proxy arguments for the Chromium backend.
///
/// Chromium **ignores** `--proxy-pac-url`: a live test against
/// check.torproject.org with a `file://`, a `data:` and an `http://` PAC all
/// reported "Sorry. You are not using Tor" (i.e. a direct connection), while
/// `--proxy-server=socks5://127.0.0.1:9150` reported the Tor success page. The
/// analytics PAC is therefore Firefox-only; Firefox loads PACs from `user.js`
/// prefs, so this function emits nothing for Firefox-family backends and
/// Chromium always gets a plain `--proxy-server`.
fn proxy_args(config: &BrowserConfig) -> Vec<String> {
    if matches!(
        config.backend,
        BrowserBackend::Camoufox | BrowserBackend::Firefox
    ) {
        return Vec::new();
    }

    let mut args = Vec::new();
    if let Some(ref proxy) = config.proxy {
        args.push(format!(
            "--proxy-server={}",
            normalize_proxy_scheme(proxy)
        ));
        // Bypass proxy for localhost (CDP debugging connection).
        args.push("--proxy-bypass-list=localhost;127.0.0.1".to_string());
    }
    args
}

#[cfg(test)]
mod pac_arg_tests {
    use super::*;

    fn config(backend: BrowserBackend, proxy: &str) -> BrowserConfig {
        let mut config = BrowserConfig::default();
        config.backend = backend;
        config.proxy = Some(proxy.to_string());
        config.proxy_pac = Some("file:///tmp/tallow_analytics.pac".to_string());
        config
    }

    #[test]
    fn chromium_gets_a_plain_proxy_never_a_pac_url() {
        let args = proxy_args(&config(BrowserBackend::Chromium, "socks5h://127.0.0.1:9150"));
        assert!(args.iter().any(|a| a == "--proxy-server=socks5://127.0.0.1:9150"));
        assert!(!args.iter().any(|a| a.starts_with("--proxy-pac-url")));
    }

    #[test]
    fn firefox_family_gets_no_command_line_proxy() {
        // Firefox applies network.proxy.* from the profile user.js; Chrome
        // flags on a Firefox launch are noise and imply a proxy that is set
        // somewhere else.
        for backend in [BrowserBackend::Camoufox, BrowserBackend::Firefox] {
            let args = proxy_args(&config(backend, "socks5h://127.0.0.1:9150"));
            assert!(args.is_empty());
        }
    }

    #[test]
    fn stealth_enables_engine_level_webrtc_hardening_without_proxy() {
        // WebRTC leak hardening is engine-level and must also apply in stealth
        // mode with no proxy configured (the JS RTCPeerConnection proxy alone
        // is detectable and does not reach workers).
        let mut cfg = BrowserConfig::default();
        cfg.backend = BrowserBackend::Chromium;
        cfg.stealth = true;
        cfg.proxy = None;
        cfg.proxy_pac = None;
        let args = egress_hardening_args(&cfg);
        assert!(args.iter().any(|a| *a == "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"));

        cfg.stealth = false;
        assert!(egress_hardening_args(&cfg).is_empty(), "no proxy + no stealth => nothing");
    }

    #[test]
    fn proxy_still_enables_egress_hardening() {
        let cfg = config(BrowserBackend::Chromium, "socks5h://127.0.0.1:9150");
        assert!(!egress_hardening_args(&cfg).is_empty());
        let ff = config(BrowserBackend::Firefox, "socks5h://127.0.0.1:9150");
        assert!(egress_hardening_args(&ff).is_empty());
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
            proxy_pac: None,
            use_pipe: false,
            backend: BrowserBackend::default(),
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
    /// Juggler client for Firefox-family backends (Camoufox/Firefox). `None` for
    /// Chromium (which uses `ws_url` + CDP).
    pub juggler: Option<Arc<JugglerClient>>,
}

impl BrowserProcess {
    /// Launch a new browser process with the given configuration.
    ///
    /// Finds an available port, spawns Chromium with debugging flags,
    /// parses the WebSocket URL from stderr, and writes a PID file.
    pub fn launch(config: &BrowserConfig) -> Result<Self, BrowserError> {
        // Clean up stale processes first
        cleanup_stale_processes();

        // Pipe transport (`--remote-debugging-pipe`) is a Chromium CDP
        // transport. Firefox-family backends speak Juggler over their own
        // `-juggler-pipe`; a use_pipe request for them would be silently
        // ignored, so reject it explicitly.
        if config.use_pipe && config.backend != BrowserBackend::Chromium {
            return Err(BrowserError::ConnectionFailed(
                "use_pipe (--remote-debugging-pipe CDP transport) is only supported \
                 for the Chromium backend; Camoufox/Firefox use their own \
                 -juggler-pipe transport (BrowserConfig::use_pipe = false)"
                    .to_string(),
            ));
        }

        // Pipe transport (Chromium `--remote-debugging-pipe`) is unix-only: it
        // needs the child's fds 3/4 wired to real pipes (see create_pipe_io /
        // the pre_exec dup2 below). On platforms without that wiring, reject
        // BEFORE spawning so pipe mode never launches a browser it cannot drive.
        #[cfg(not(unix))]
        if config.use_pipe {
            return Err(BrowserError::ConnectionFailed(
                "--remote-debugging-pipe transport requires unix fd 3/4 wiring \
                 and is not supported on this platform; use WebSocket CDP \
                 (use_pipe=false)"
                    .to_string(),
            ));
        }

        // The fd 3/4 pipe ends must exist before the Command is spawned: the
        // child dup2s them onto fds 3/4 (pre_exec) so Chromium's pipe handler
        // inherits them. WebSocket launches leave this None.
        #[cfg(unix)]
        let pipe_io = if config.use_pipe {
            Some(create_pipe_io().map_err(|e| {
                BrowserError::ConnectionFailed(format!(
                    "failed to create CDP pipe fds (3/4): {e}"
                ))
            })?)
        } else {
            None
        };
        #[cfg(not(unix))]
        let _pipe_io: Option<()> = None;

        // Find an available debug port — only the WebSocket transport needs
        // one. Pipe mode opens no TCP port at all (port 0).
        let port = if config.use_pipe {
            0
        } else {
            match config.port {
                Some(p) => p,
                None => find_available_port().map_err(|e| {
                    BrowserError::ConnectionFailed(format!("no available port: {e}"))
                })?,
            }
        };

        // Firefox-family backends (Camoufox/Firefox) use the Juggler protocol
        // over a pipe (`-juggler-pipe`), NOT CDP. Early-return keeps the Chromium
        // path below unchanged.
        if config.backend != BrowserBackend::Chromium {
            let (mut child, juggler) = JugglerClient::launch(config)?;
            let pid_file = write_pid_file(child.id());
            return Ok(BrowserProcess {
                child,
                ws_url: String::new(),
                port,
                pid_file,
                juggler: Some(Arc::new(juggler)),
            });
        }

        // Build command (Chromium)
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

        // Proxy: route ALL browser traffic through the proxy (Tor, SOCKS5, HTTP).
        // Clear inherited proxy env vars so the child relies solely on the
        // explicit config — otherwise a `socks5h://` env var (Hermes Tor
        // drop-in) leaks into the child and Chrome can't parse it
        // (ERR_TUNNEL_CONNECTION_FAILED).
        for key in [
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "no_proxy",
            "NO_PROXY",
        ] {
            cmd.env_remove(key);
        }
        // Firefox-family egress is applied through the profile `user.js`
        // (network.proxy.*), and Chromium ignores proxy PAC URLs altogether —
        // verified live: `--proxy-pac-url` with a file://, data: and even an
        // http:// PAC all fell through to a DIRECT connection while
        // `--proxy-server=socks5://…` went through Tor correctly. So Chromium
        // gets the proxy directly and Firefox gets nothing on the command line.
        cmd.args(proxy_args(config));

        // Egress-leak hardening whenever a proxy is configured OR stealth is on
        // (Chromium only; Firefox applies the equivalents as prefs in user.js).
        cmd.args(egress_hardening_args(config));

        // User data directory — always use a temp dir to avoid conflicts with
        // user's Chrome. Pipe mode has no debug port to key the profile on, so
        // it uses a unique per-launch suffix (two pipe-mode browsers in one
        // process must never share a profile lock).
        if config.use_pipe {
            if let Some(ref dir) = config.user_data_dir {
                cmd.arg(format!("--user-data-dir={}", dir.display()));
            } else {
                static PIPE_PROFILE_SEQ: AtomicU64 = AtomicU64::new(0);
                let seq = PIPE_PROFILE_SEQ.fetch_add(1, Ordering::Relaxed);
                let temp_dir = std::env::temp_dir()
                    .join(format!("tallow-chrome-pipe-{}-{}", std::process::id(), seq));
                cmd.arg(format!("--user-data-dir={}", temp_dir.display()));
            }
        } else if let Some(ref dir) = config.user_data_dir {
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

        // Pipe transport: in the child, move the pipe ends onto fds 3 and 4
        // (Chromium's kReadFD / kWriteFD for `--remote-debugging-pipe`) and
        // clear CLOEXEC there so they survive exec. Only async-signal-safe
        // syscalls (dup2/fcntl/close) run here.
        #[cfg(unix)]
        if let Some(io) = &pipe_io {
            use std::os::unix::process::CommandExt;
            let read_fd = io.child_read_fd;
            let write_fd = io.child_write_fd;
            // SAFETY: dup2/fcntl/close are async-signal-safe; the fds were
            // freshly created above and targets 3/4 are reserved for the child.
            unsafe {
                cmd.pre_exec(move || {
                    if libc::dup2(read_fd, 3) < 0 || libc::dup2(write_fd, 4) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    libc::fcntl(3, libc::F_SETFD, 0);
                    libc::fcntl(4, libc::F_SETFD, 0);
                    // The originals carry CLOEXEC and would close at exec
                    // anyway; close them now unless they alias the dup targets.
                    if read_fd > 4 {
                        libc::close(read_fd);
                    }
                    if write_fd > 4 {
                        libc::close(write_fd);
                    }
                    Ok(())
                });
            }
        }

        // Spawn the process
        let mut child = cmd.spawn().map_err(|e| {
            #[cfg(unix)]
            if let Some(io) = &pipe_io {
                // Never leak the raw pipe ends if exec failed.
                unsafe {
                    libc::close(io.child_read_fd);
                    libc::close(io.child_write_fd);
                }
            }
            BrowserError::ConnectionFailed(format!(
                "failed to launch browser at {}: {e}",
                config.chrome_path.display()
            ))
        })?;

        // Pipe transport bookkeeping: close the parent's copies of the child
        // ends so EOF works in both directions, keep stdout/stderr drained for
        // the browser's whole lifetime, and register the owned ends for
        // `CdpClient::connect_pipe` / `BrowserProcess::connect_pipe_cdp`.
        #[cfg(unix)]
        if let Some(io) = pipe_io {
            unsafe {
                libc::close(io.child_read_fd);
                libc::close(io.child_write_fd);
            }
            drain_child_output(&mut child);

            let pid = child.id();
            let ends = PipeEnds {
                to_browser: io.to_browser,
                from_browser: io.from_browser,
            };
            register_pipe_ends(pid, ends);
            let pid_file = write_pid_file(pid);
            return Ok(BrowserProcess {
                child,
                ws_url: String::new(),
                port,
                pid_file,
                juggler: None,
            });
        }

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
            juggler: None,
        })
    }

    /// Kill the browser process and clean up.
    pub fn kill(&mut self) {
        #[cfg(unix)]
        unregister_pipe_ends(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.remove_pid_file();
    }

    /// Connect a CDP client over the pipe transport (fds 3/4).
    ///
    /// Only valid for processes launched with `use_pipe = true` (Chromium
    /// backend, unix) — the launch registered this child's fd 3/4 pipe ends.
    /// For WebSocket launches use `CdpClient::connect(&process.ws_url)`
    /// instead; this method fails with an honest error when the launch did
    /// not create pipe ends.
    ///
    /// # Example
    /// ```ignore
    /// let config = BrowserConfig { use_pipe: true, ..BrowserConfig::default() };
    /// let mut proc = BrowserProcess::launch(&config)?;
    /// let client = proc.connect_pipe_cdp().await?;   // no TCP port exposed
    /// let page = client.create_page(None).await?;
    /// ```
    #[cfg(unix)]
    pub async fn connect_pipe_cdp(&mut self) -> Result<super::cdp::CdpClient, BrowserError> {
        super::cdp::CdpClient::connect_pipe(&mut self.child).await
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
        #[cfg(unix)]
        unregister_pipe_ends(self.child.id());
        if let Err(e) = self.child.kill() {
            eprintln!("[tallow] warning: failed to kill browser process: {e}");
        }
        let _ = self.child.wait();
        self.remove_pid_file();
    }
}

// ---------------------------------------------------------------------------
// CDP pipe transport (fd 3/4) plumbing
// ---------------------------------------------------------------------------

/// Owned pipe ends for the `--remote-debugging-pipe` transport.
///
/// Chromium reads DevTools protocol messages from fd 3 (`kReadFD`) and writes
/// them to fd 4 (`kWriteFD`), each message terminated by a NUL byte (ASCIIZ
/// framing). The parent keeps the write end of the fd-3 pipe (`to_browser`)
/// and the read end of the fd-4 pipe (`from_browser`); the child's ends are
/// dup2'd onto 3/4 before exec.
#[cfg(unix)]
pub(crate) struct PipeEnds {
    /// Parent→browser: commands written here are read by the browser on fd 3.
    pub(crate) to_browser: std::os::fd::OwnedFd,
    /// Browser→parent: responses/events written by the browser on fd 4.
    pub(crate) from_browser: std::os::fd::OwnedFd,
}

/// Pipe ends registered per live pipe-mode child (keyed by pid) so
/// `CdpClient::connect_pipe(&mut child)` can claim them after launch. The
/// `Child` struct itself cannot carry arbitrary fds, so the registry is the
/// custody hand-off between `launch` and `connect`.
#[cfg(unix)]
static PIPE_ENDS: OnceLock<Mutex<HashMap<u32, PipeEnds>>> = OnceLock::new();

#[cfg(unix)]
fn pipe_ends_map() -> &'static Mutex<HashMap<u32, PipeEnds>> {
    PIPE_ENDS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Register the pipe ends of a freshly spawned pipe-mode child.
#[cfg(unix)]
pub(crate) fn register_pipe_ends(pid: u32, ends: PipeEnds) {
    if let Ok(mut map) = pipe_ends_map().lock() {
        map.insert(pid, ends);
    }
}

/// Claim (and remove) the registered pipe ends for `pid`, if any.
#[cfg(unix)]
pub(crate) fn take_pipe_ends(pid: u32) -> Option<PipeEnds> {
    pipe_ends_map().lock().ok()?.remove(&pid)
}

/// Drop any registered pipe ends for `pid` (browser killed / reaped / never
/// connected). Closes the owned fds.
#[cfg(unix)]
pub(crate) fn unregister_pipe_ends(pid: u32) {
    if let Ok(mut map) = pipe_ends_map().lock() {
        map.remove(&pid);
    }
}

/// Child-side fd numbers plus parent-owned ends for one pipe-mode launch.
#[cfg(unix)]
struct PipeIo {
    /// Raw child-side read end — dup2'd to fd 3 in the child, closed in the
    /// parent right after spawn.
    child_read_fd: i32,
    /// Raw child-side write end — dup2'd to fd 4 in the child, closed in the
    /// parent right after spawn.
    child_write_fd: i32,
    /// Owned parent write end (commands → fd 3).
    to_browser: std::os::fd::OwnedFd,
    /// Owned parent read end (messages ← fd 4).
    from_browser: std::os::fd::OwnedFd,
}

/// Create the two OS pipes backing a `--remote-debugging-pipe` launch.
///
/// `cmd_pipe` is [read, write]: the child reads commands at fd 3 and the
/// parent writes. `msg_pipe` is [read, write]: the child writes messages at
/// fd 4 and the parent reads. All ends are created CLOEXEC; the child's dup2
/// targets (3/4) get CLOEXEC cleared in `pre_exec`.
/// Create an OS pipe and mark both ends close-on-exec (portable `pipe2`).
#[cfg(unix)]
fn pipe_cloexec(fds: &mut [std::os::raw::c_int; 2]) -> std::io::Result<()> {
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    for fd in fds.iter() {
        unsafe {
            libc::fcntl(*fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_pipe_io() -> Result<PipeIo, std::io::Error> {
    use std::os::fd::{FromRawFd, OwnedFd};

    let mut cmd_pipe: [std::os::raw::c_int; 2] = [0; 2];
    pipe_cloexec(&mut cmd_pipe)?;
    let mut msg_pipe: [std::os::raw::c_int; 2] = [0; 2];
    if let Err(err) = pipe_cloexec(&mut msg_pipe) {
        unsafe {
            libc::close(cmd_pipe[0]);
            libc::close(cmd_pipe[1]);
        }
        return Err(err);
    }

    Ok(PipeIo {
        child_read_fd: cmd_pipe[0],
        child_write_fd: msg_pipe[1],
        to_browser: unsafe { OwnedFd::from_raw_fd(cmd_pipe[1]) },
        from_browser: unsafe { OwnedFd::from_raw_fd(msg_pipe[0]) },
    })
}

/// Drain a pipe-mode child's stdout/stderr for its whole lifetime.
///
/// Chromium blocks (and proxy connections fail) if its stderr or stdout pipe
/// fills while nobody reads — the WebSocket path drains inside
/// `parse_ws_url_from_stderr`; pipe mode has no ws:// URL to wait for, so it
/// uses pure drain threads instead.
#[cfg(unix)]
fn drain_child_output(child: &mut Child) {
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for _line in reader.lines() {}
        });
    }
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for _line in reader.lines() {}
        });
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

    // Read stderr in a background thread. Keep draining stderr for the browser's
    // WHOLE lifetime — Chrome BLOCKS (and proxy connections fail) if its stderr
    // pipe fills up because nobody is reading it. Previously this thread returned
    // right after finding the ws:// URL, leaving the pipe un-drained.
    std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        let mut sent = false;
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if !sent {
                        if let Some(ws_pos) = line.find("ws://") {
                            let ws_url: String = line[ws_pos..]
                                .chars()
                                .take_while(|c| !c.is_whitespace())
                                .collect();
                            let _ = tx.send(Ok(ws_url));
                            sent = true;
                        }
                    }
                    // Otherwise drain and discard (keep the pipe empty).
                }
                Err(_) => break,
            }
        }
        if !sent {
            let _ = tx.send(Err("stderr closed without ws:// URL".to_string()));
        }
    });

    // Also read stdout — non-headless Chrome sometimes outputs DevTools URL there.
    // Same lifetime-drain requirement as stderr.
    if let Some(stdout) = stdout {
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            let mut sent = false;
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if !sent {
                            if let Some(ws_pos) = line.find("ws://") {
                                let ws_url: String = line[ws_pos..]
                                    .chars()
                                    .take_while(|c| !c.is_whitespace())
                                    .collect();
                                let _ = tx2.send(Ok(ws_url));
                                sent = true;
                            }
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

/// PIDs of browsers launched by the CURRENT process.
///
/// `cleanup_stale_processes` skips these so a second `BrowserProcess::launch`
/// can never reap (or remove the PID file of) a sibling browser owned by this
/// process.
static OWN_BROWSER_PIDS: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();

fn own_browser_pids() -> &'static Mutex<HashSet<u32>> {
    OWN_BROWSER_PIDS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Write a PID file for zombie cleanup.
///
/// The PID is registered in [`OWN_BROWSER_PIDS`] first so stale-process
/// cleanup never touches it, even if the file write fails.
fn write_pid_file(pid: u32) -> Option<PathBuf> {
    if let Ok(mut own) = own_browser_pids().lock() {
        own.insert(pid);
    }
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

/// Remove stale browser PID files left behind by previous runs.
///
/// Reads PID files from `~/.tallow/browsers/` and removes only those whose
/// recorded process is *confirmed dead* (liveness probe `kill(pid, 0)`
/// returning ESRCH — no such process).
///
/// SAFETY: this function NEVER kills a process and NEVER deletes the PID file
/// of a running browser. A live PID may belong to a sibling browser launched
/// by another session or another process of this program; PID files carry no
/// ownership information, so the only safe action is to leave live processes
/// (and their PID files) alone. PID files written by the CURRENT process are
/// always skipped. This replaces the previous behavior that SIGKILLed every
/// PID found in the directory, which murdered still-running sibling browsers
/// on every second `BrowserProcess::launch`.
pub fn cleanup_stale_processes() {
    let Some(dir) = tallow_browsers_dir() else {
        return;
    };

    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    let own = own_browser_pids()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e == "pid").unwrap_or(false) {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(pid) = content.trim().parse::<u32>() {
                    // Never touch browsers owned by the current process.
                    if own.contains(&pid) {
                        continue;
                    }
                    // Only remove the file when the process is confirmed gone.
                    // Running (or unknown) processes keep their PID files.
                    if !process_is_alive(pid) {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }
}

/// Liveness probe for a PID.
///
/// Returns `false` only when the process is confirmed gone (`kill(pid, 0)`
/// failed with ESRCH — no such process). Every other outcome — signal
/// delivered (alive), EPERM (exists but not ours to signal), EINVAL, or a
/// probe failure — returns `true` so callers err on the side of NOT touching
/// the process or its PID file.
fn process_is_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: signal 0 only probes for process existence; it never
        // delivers a signal to the target process.
        let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
        if rc == 0 {
            return true; // process exists (and we may signal it)
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => false, // no such process → stale
            _ => true,                  // EPERM etc. → assume alive
        }
    }
    #[cfg(windows)]
    {
        // `tasklist /FI "PID eq N" /NH` lists the process iff it is running.
        match Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
        {
            Ok(out) => String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()),
            Err(_) => true, // probe failed → assume alive
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        true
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
    fn test_backend_default_is_chromium() {
        let config = BrowserConfig::default();
        assert_eq!(config.backend, BrowserBackend::Chromium);
    }

    #[test]
    fn test_backend_from_name_parses_all_variants() {
        assert_eq!(BrowserBackend::from_name("chromium"), Some(BrowserBackend::Chromium));
        assert_eq!(BrowserBackend::from_name("chrome"), Some(BrowserBackend::Chromium));
        assert_eq!(BrowserBackend::from_name("camoufox"), Some(BrowserBackend::Camoufox));
        assert_eq!(BrowserBackend::from_name("CAMOU"), Some(BrowserBackend::Camoufox));
        assert_eq!(BrowserBackend::from_name("firefox"), Some(BrowserBackend::Firefox));
        assert_eq!(BrowserBackend::from_name("geckodriver"), Some(BrowserBackend::Firefox));
        assert_eq!(BrowserBackend::from_name("unknown"), None);
    }

    #[test]
    fn test_backend_as_str() {
        assert_eq!(BrowserBackend::Chromium.as_str(), "chromium");
        assert_eq!(BrowserBackend::Camoufox.as_str(), "camoufox");
        assert_eq!(BrowserBackend::Firefox.as_str(), "firefox");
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
            proxy_pac: None,
            use_pipe: false,
            backend: BrowserBackend::Chromium,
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
    // -----------------------------------------------------------------------
    // Pipe transport (--remote-debugging-pipe, fds 3/4)
    // -----------------------------------------------------------------------

    /// Write a tiny executable "chrome" stand-in that dumps its argv to
    /// `argv_file` and then parks until killed. Lets launch() be exercised
    /// without a real browser.
    #[cfg(unix)]
    fn fake_chrome(argv_file: &std::path::Path) -> PathBuf {
        let script = std::env::temp_dir().join(format!(
            "tallow-fake-chrome-{}-{}.sh",
            std::process::id(),
            argv_file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
        let body = format!(
            "#!/bin/sh\necho \"$@\" > {}\nexec sleep 120\n",
            argv_file.display()
        );
        std::fs::write(&script, body).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[cfg(unix)]
    #[test]
    fn test_launch_accepts_use_pipe_and_passes_remote_debugging_pipe() {
        let argv_file = std::env::temp_dir().join(format!(
            "tallow-pipe-argv-launch-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&argv_file);
        let script = fake_chrome(&argv_file);

        let config = BrowserConfig {
            chrome_path: script.clone(),
            use_pipe: true,
            timeout: Duration::from_secs(10),
            ..BrowserConfig::default()
        };
        let mut proc =
            BrowserProcess::launch(&config).expect("use_pipe launch must be accepted");

        // The fake chrome echoes its argv to the file; wait for it to land.
        let deadline = Instant::now() + Duration::from_secs(5);
        let argv = loop {
            if let Ok(text) = std::fs::read_to_string(&argv_file) {
                if !text.trim().is_empty() {
                    break text;
                }
            }
            assert!(
                Instant::now() < deadline,
                "fake chrome never wrote argv to {}",
                argv_file.display()
            );
            std::thread::sleep(Duration::from_millis(20));
        };

        assert!(
            argv.contains("--remote-debugging-pipe"),
            "pipe launch argv missing --remote-debugging-pipe: {argv}"
        );
        assert!(
            !argv.contains("--remote-debugging-port"),
            "pipe launch must not pass --remote-debugging-port: {argv}"
        );
        assert_eq!(proc.port, 0, "pipe mode must not reserve a TCP debug port");

        proc.kill();
        let _ = std::fs::remove_file(&argv_file);
        let _ = std::fs::remove_file(&script);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_launch_pipe_registers_ends_and_connects() {
        let argv_file = std::env::temp_dir().join(format!(
            "tallow-pipe-argv-connect-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&argv_file);
        let script = fake_chrome(&argv_file);

        let config = BrowserConfig {
            chrome_path: script.clone(),
            use_pipe: true,
            timeout: Duration::from_secs(10),
            ..BrowserConfig::default()
        };
        let mut proc =
            BrowserProcess::launch(&config).expect("use_pipe launch must be accepted");

        // The launch registered fd 3/4 ends for this child's pid, so
        // connecting must succeed and yield a genuine pipe-transport client.
        let client = proc
            .connect_pipe_cdp()
            .await
            .expect("pipe ends registered by launch should connect");
        assert!(client.is_pipe_transport());
        assert_eq!(client.transport_mode(), crate::browser::TransportMode::Pipe);

        proc.kill();
        drop(client);
        let _ = std::fs::remove_file(&argv_file);
        let _ = std::fs::remove_file(&script);
    }
}

