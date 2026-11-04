//! Tor control port protocol client.
//!
//! Connects to a running Tor daemon's control port and issues commands
//! such as AUTHENTICATE and SIGNAL NEWNYM (circuit rotation).

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::Instant;

/// Minimum interval between NEWNYM signals (Tor enforces 10 seconds).
const NEWNYM_MIN_INTERVAL: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Errors returned by Tor control port operations.
#[derive(Debug)]
pub enum TorError {
    /// Cannot connect to the control port.
    ControlPortRefused(String),
    /// Authentication was rejected by the Tor daemon.
    AuthFailed(String),
    /// SIGNAL NEWNYM was issued too soon after the previous one.
    NewnymTooFast {
        /// Milliseconds the caller should wait before retrying.
        wait_ms: u64,
    },
    /// A new circuit could not be built.
    CircuitBuildFailed,
    /// The Tor daemon process has exited unexpectedly.
    DaemonCrashed {
        /// Process ID of the crashed daemon.
        pid: u32,
    },
    /// The `tor` binary was not found on `$PATH`.
    NotInstalled,
    /// Generic I/O error.
    Io(String),
    /// Unexpected / malformed control-port response.
    Protocol(String),
}

impl fmt::Display for TorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TorError::ControlPortRefused(msg) => {
                write!(f, "tor control port refused: {msg}")
            }
            TorError::AuthFailed(msg) => write!(f, "tor auth failed: {msg}"),
            TorError::NewnymTooFast { wait_ms } => {
                write!(f, "NEWNYM too fast, wait {wait_ms}ms")
            }
            TorError::CircuitBuildFailed => write!(f, "circuit build failed"),
            TorError::DaemonCrashed { pid } => {
                write!(f, "tor daemon crashed (pid {pid})")
            }
            TorError::NotInstalled => write!(f, "tor binary not found"),
            TorError::Io(msg) => write!(f, "tor I/O error: {msg}"),
            TorError::Protocol(msg) => {
                write!(f, "tor protocol error: {msg}")
            }
        }
    }
}

impl std::error::Error for TorError {}

impl From<std::io::Error> for TorError {
    fn from(e: std::io::Error) -> Self {
        TorError::Io(e.to_string())
    }
}

// ---------------------------------------------------------------------------
// Supporting types
// ---------------------------------------------------------------------------

/// How to authenticate with the Tor control port.
#[derive(Debug, Clone)]
pub enum AuthMethod {
    /// No authentication required (ControlPort has no auth configured).
    None,
    /// Cookie-based authentication — read the cookie file and present it.
    Cookie(PathBuf),
    /// Password (hashed-password) authentication.
    Password(String),
    /// Try well-known cookie paths, then fall back to `None`.
    AutoDetect,
}

/// Ordered candidate control-auth cookie paths probed by
/// [`AuthMethod::AutoDetect`]:
///
/// 1. system Tor conventions (`/var/run/tor`, `/run/tor`, `/var/lib/tor`)
/// 2. the `/tmp/tor_data` manual-daemon layout used by Tallow ops
/// 3. Tallow managed-instance data dirs (`<data_dir>/instance_*/control_auth_cookie`)
///    — a daemon spawned by `TorManager::start` writes its cookie here, and
///    without this candidate every manager-spawned daemon fails control-port
///    auth with a 515 (audit finding B2).
///
/// Pure (no filesystem probing) so it is unit-testable without a daemon.
pub fn autodetect_cookie_candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![
        "/var/run/tor/control.authcookie".into(),
        "/run/tor/control.authcookie".into(),
        "/var/lib/tor/control_auth_cookie".into(),
        "/tmp/tor_data/control_auth_cookie".into(),
        // User-scoped daemons (systemd `tor-user`, the ops layout persisted at
        // ~/.config/tor/torrc-user) keep their cookie outside /tmp/tor_data and
        // outside the Tallow data dir. Without these, a healthy 9151 daemon
        // fails AutoDetect auth and is reported as "no system Tor".
        "/tmp/tor_user/control_auth_cookie".into(),
    ];
    if let Some(base) = tallow_tor_base_dir() {
        // An external daemon run with the data dir as its DataDirectory.
        out.push(base.join("control_auth_cookie"));
        // Managed instances: `instance_0`, `instance_1`, ...
        if let Ok(entries) = std::fs::read_dir(&base) {
            let mut instances: Vec<_> = entries
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with("instance_")
                })
                .collect();
            instances.sort_by_key(|e| e.file_name());
            for entry in instances {
                out.push(entry.path().join("control_auth_cookie"));
            }
        }
    }
    out
}

/// Tallow's managed-Tor data-dir root for the current platform
/// (`~/.local/share/tallow/tor` on Linux, the macOS Application Support
/// equivalent, or `%LOCALAPPDATA%\tallow\tor` on Windows).
fn tallow_tor_base_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|d| PathBuf::from(d).join("tallow").join("tor"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var("HOME").ok().map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join("tallow")
                .join("tor")
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var("HOME").ok().map(|h| {
            PathBuf::from(h)
                .join(".local")
                .join("share")
                .join("tallow")
                .join("tor")
        })
    }
}

/// Information about a single Tor circuit.
#[derive(Debug, Clone)]
pub struct CircuitInfo {
    /// Circuit identifier.
    pub id: u32,
    /// Current status string (e.g. `"BUILT"`, `"EXTENDED"`).
    pub status: String,
    /// Relay fingerprints / nicknames forming the circuit path.
    pub path: Vec<String>,
}

// ---------------------------------------------------------------------------
// TorControlPort
// ---------------------------------------------------------------------------

/// A client for the Tor control-port protocol (spec: `control-spec.txt`).
///
/// All public methods require `&mut self` because the underlying TCP
/// connection is stateful.
pub struct TorControlPort {
    reader: BufReader<tokio::io::ReadHalf<TcpStream>>,
    writer: tokio::io::WriteHalf<TcpStream>,
    authenticated: bool,
    last_newnym: Option<Instant>,
}

impl TorControlPort {
    /// Connect to a Tor control port at the given address.
    pub async fn connect(addr: SocketAddr) -> Result<Self, TorError> {
        let stream = TcpStream::connect(addr).await.map_err(|e| {
            TorError::ControlPortRefused(format!("{addr}: {e}"))
        })?;

        let (read_half, write_half) = tokio::io::split(stream);

        Ok(Self {
            reader: BufReader::new(read_half),
            writer: write_half,
            authenticated: false,
            last_newnym: None,
        })
    }

    /// Authenticate with the Tor daemon.
    pub async fn authenticate(
        &mut self,
        method: AuthMethod,
    ) -> Result<(), TorError> {
        // Resolve AutoDetect into a concrete method first to avoid
        // async recursion (which requires boxing).
        let resolved = match method {
            AuthMethod::AutoDetect => {
                // Probe well-known cookie locations, the `/tmp/tor_data`
                // manual-daemon layout used by Tallow ops, and Tallow's own
                // managed-instance data dirs (`~/.local/share/tallow/tor/
                // instance_*/control_auth_cookie`, etc.). A daemon spawned by
                // `TorManager::start` writes its cookie into its instance
                // data dir — without these candidates every manager-spawned
                // daemon fails control-port auth with a 515 (audit finding B2).
                let mut found = None;
                for path in autodetect_cookie_candidates() {
                    if tokio::fs::metadata(&path).await.is_ok() {
                        found = Some(AuthMethod::Cookie(path));
                        break;
                    }
                }
                found.unwrap_or(AuthMethod::None)
            }
            other => other,
        };

        match resolved {
            AuthMethod::None => {
                self.send_command("AUTHENTICATE\r\n").await?;
            }
            AuthMethod::Cookie(path) => {
                let cookie = tokio::fs::read(&path).await.map_err(|e| {
                    TorError::AuthFailed(format!(
                        "cannot read cookie {}: {e}",
                        path.display()
                    ))
                })?;
                let hex = hex::encode(&cookie);
                self.send_command(&format!("AUTHENTICATE {hex}\r\n"))
                    .await?;
            }
            AuthMethod::Password(ref pw) => {
                let escaped = pw.replace('\\', "\\\\").replace('"', "\\\"");
                self.send_command(&format!(
                    "AUTHENTICATE \"{escaped}\"\r\n"
                ))
                .await?;
            }
            AuthMethod::AutoDetect => unreachable!(),
        }

        self.expect_ok().await?;
        self.authenticated = true;
        Ok(())
    }

    /// Request a new Tor circuit via `SIGNAL NEWNYM`.
    ///
    /// If fewer than 10 seconds have elapsed since the last NEWNYM, this
    /// method **sleeps** for the remaining time before issuing the signal
    /// (Tor silently ignores rapid NEWNYM requests).
    pub async fn signal_newnym(&mut self) -> Result<(), TorError> {
        if let Some(last) = self.last_newnym {
            let elapsed = last.elapsed();
            if elapsed < NEWNYM_MIN_INTERVAL {
                let remaining = NEWNYM_MIN_INTERVAL - elapsed;
                tokio::time::sleep(remaining).await;
            }
        }

        self.send_command("SIGNAL NEWNYM\r\n").await?;
        self.expect_ok().await?;
        self.last_newnym = Some(Instant::now());
        Ok(())
    }

    /// Issue a `GETINFO` command and return the value string.
    pub async fn get_info(
        &mut self,
        key: &str,
    ) -> Result<String, TorError> {
        self.send_command(&format!("GETINFO {key}\r\n")).await?;
        let response = self.read_response().await?;

        // Successful GETINFO returns a multi-line reply:
        //   250-{key}={value}
        //   250 OK
        // We extract the value from the first line.
        for line in &response {
            // Match both "250-key=value" and "250+key=value"
            if let Some(rest) = line
                .strip_prefix("250-")
                .or_else(|| line.strip_prefix("250+"))
            {
                if let Some((_k, v)) = rest.split_once('=') {
                    return Ok(v.to_string());
                }
            }
            // Single-line "250 key=value" (some Tor versions)
            if let Some(rest) = line.strip_prefix("250 ") {
                if let Some((_k, v)) = rest.split_once('=') {
                    return Ok(v.to_string());
                }
            }
        }

        Err(TorError::Protocol(format!(
            "no value in GETINFO response: {response:?}"
        )))
    }

    /// Issue a `GETINFO` command and return the full multi-line value.
    ///
    /// Multi-line replies look like:
    /// ```text
    /// 250+circuit-status=
    /// 479 BUILT $A~n1,$B~n2,$C~n3 ...
    /// .
    /// 250 OK
    /// ```
    /// [`get_info`] returns only the remainder of the header line (empty here),
    /// so callers that need the body — circuit-status, ns/id/&lt;fpr&gt; — must use
    /// this instead.
    pub async fn get_info_multiline(&mut self, key: &str) -> Result<String, TorError> {
        self.send_command(&format!("GETINFO {key}\r\n")).await?;
        let response = self.read_response().await?;

        let mut in_body = false;
        let mut out = String::new();
        for line in &response {
            if !in_body {
                if let Some(rest) = line.strip_prefix("250+") {
                    if let Some((k, v)) = rest.split_once('=') {
                        if k == key {
                            in_body = true;
                            if !v.is_empty() {
                                out.push_str(v);
                                out.push('\n');
                            }
                        }
                    }
                    continue;
                }
                continue;
            }
            if line == "." || line.starts_with("250 ") {
                break;
            }
            out.push_str(line);
            out.push('\n');
        }

        if in_body {
            Ok(out)
        } else {
            Err(TorError::Protocol(format!(
                "no multi-line value for {key}: {response:?}"
            )))
        }
    }

    /// Retrieve the IP address of the exit hop of every BUILT circuit.
    ///
    /// `GETINFO address` is **not** the exit: it is the daemon's own detected
    /// address and returns `0.0.0.0` for a client-only Tor, which made
    /// `--tor`'s cross-check always fail. The circuit exit is only obtainable
    /// as a fingerprint from `circuit-status` plus an `ns/id/<fpr>` lookup,
    /// which carries the relay's IP.
    pub async fn get_exit_ips(&mut self) -> Result<Vec<IpAddr>, TorError> {
        let circuits = self.get_info_multiline("circuit-status").await?;
        let fingerprints = exit_fingerprints(&circuits);
        if fingerprints.is_empty() {
            return Err(TorError::Protocol(
                "no BUILT circuit with an exit hop".to_string(),
            ));
        }

        let mut ips: Vec<IpAddr> = Vec::new();
        // Cover the whole circuit table: a Tor daemon commonly holds dozens of
        // BUILT circuits, and the one the browser used is rarely the first.
        // Capping this (it was 4) made the cross-check miss the browser's exit
        // and report a false "proxy may be bypassed" warning.
        for fp in fingerprints.into_iter().take(32) {
            let ns = self.get_info_multiline(&format!("ns/id/{fp}")).await?;
            if let Some(ip) = parse_ns_id_ip(&ns) {
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }

        if ips.is_empty() {
            Err(TorError::Protocol(
                "could not resolve any circuit exit relay address".to_string(),
            ))
        } else {
            Ok(ips)
        }
    }

    /// Retrieve the exit-node IP of the first BUILT circuit.
    pub async fn get_exit_ip(&mut self) -> Result<IpAddr, TorError> {
        self.get_exit_ips()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| TorError::Protocol("no circuit exit".to_string()))
    }

    /// Resolve a hostname through the Tor network via the control-port
    /// `RESOLVE` command — DNS happens at the exit, so there is no local DNS
    /// leak. Returns the first resolved address.
    ///
    /// This is the real, daemon-backed primitive behind the stdlib
    /// `net.tor_resolve` facade (one documented API for .tl callers).
    pub async fn resolve(&mut self, hostname: &str) -> Result<IpAddr, TorError> {
        validate_resolve_hostname(hostname)?;
        self.send_command(&format!("RESOLVE {hostname}\r\n")).await?;
        let response = self.read_response().await?;
        parse_resolve_response(&response)
    }

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    /// Write a raw command string to the control port.
    async fn send_command(&mut self, cmd: &str) -> Result<(), TorError> {
        self.writer
            .write_all(cmd.as_bytes())
            .await
            .map_err(|e| TorError::Io(e.to_string()))?;
        self.writer
            .flush()
            .await
            .map_err(|e| TorError::Io(e.to_string()))?;
        Ok(())
    }

    /// Read a complete (possibly multi-line) control-port response.
    ///
    /// Two reply shapes exist:
    ///   - plain:      `250-KEY=value` continuation lines, then `250 OK`
    ///   - data reply: `250+KEY=` header, value lines, a lone `.`, then `250 OK`
    ///
    /// The terminator of a plain reply is the first line whose 4th byte is a
    /// space. That test must NOT be applied inside a data reply: a value line
    /// like `479 BUILT $…` also has a space at index 3, which previously ended
    /// the read after the first circuit and made every multi-line GETINFO
    /// (`circuit-status`, `ns/id/<fpr>`) look empty.
    async fn read_response(&mut self) -> Result<Vec<String>, TorError> {
        let mut lines = Vec::new();
        let mut in_data = false;
        // Hard cap: a malformed peer must not spin here forever.
        for _ in 0..10_000 {
            let mut line = String::new();
            let n = self
                .reader
                .read_line(&mut line)
                .await
                .map_err(|e| TorError::Io(e.to_string()))?;
            if n == 0 {
                return Err(TorError::Io(
                    "control port connection closed".into(),
                ));
            }
            let trimmed = line.trim_end().to_string();

            if in_data {
                let done = trimmed == ".";
                lines.push(trimmed);
                if done {
                    in_data = false;
                }
                continue;
            }

            // A data reply starts with `250+KEY=`.
            let is_data_header = trimmed.starts_with("250+");
            let is_final = trimmed
                .as_bytes()
                .get(3)
                .map_or(true, |&ch| ch == b' ');

            lines.push(trimmed);

            if is_data_header {
                in_data = true;
                continue;
            }
            if is_final {
                break;
            }
        }
        Ok(lines)
    }

    /// Read a response and assert that the status code is 250 (OK).
    async fn expect_ok(&mut self) -> Result<(), TorError> {
        let lines = self.read_response().await?;
        let last = lines.last().ok_or_else(|| {
            TorError::Protocol("empty response".into())
        })?;

        if last.starts_with("250") {
            return Ok(());
        }
        if last.starts_with("515") {
            return Err(TorError::AuthFailed(last.clone()));
        }
        Err(TorError::Protocol(format!("expected 250, got: {last}")))
    }
}

/// Reject hostnames that would break out of the single-line `RESOLVE`
/// command (whitespace / CR / LF would let a caller inject extra
/// control-port commands).
fn validate_resolve_hostname(hostname: &str) -> Result<(), TorError> {
    if hostname.is_empty()
        || hostname
            .chars()
            .any(|c| c.is_whitespace() || c == '\r' || c == '\n')
    {
        return Err(TorError::Protocol(format!(
            "invalid hostname for RESOLVE: {hostname:?}"
        )));
    }
    Ok(())
}

/// Parse a control-port `RESOLVE` reply into the first resolved address.
///
/// Successful replies look like (final line is `250 OK`, data lines carry
/// `hostname=ip`; a one-line reply is `250 hostname=ip`). Any non-250 status
/// (e.g. `511` — resolution failed at the exit) is an honest error.
fn parse_resolve_response(response: &[String]) -> Result<IpAddr, TorError> {
    let last = response
        .last()
        .ok_or_else(|| TorError::Protocol("empty RESOLVE response".into()))?;
    if !last.starts_with("250") {
        return Err(TorError::Protocol(format!(
            "RESOLVE failed at the exit: {last}"
        )));
    }
    for line in response {
        let rest = line
            .strip_prefix("250-")
            .or_else(|| line.strip_prefix("250+"))
            .or_else(|| line.strip_prefix("250 "));
        if let Some(rest) = rest {
            // Data line is "hostname=1.2.3.4" (possibly "ip1,ip2" answers).
            if let Some((_host, v)) = rest.split_once('=') {
                let first = v.split(',').next().unwrap_or(v).trim();
                if let Ok(ip) = first.parse::<IpAddr>() {
                    return Ok(ip);
                }
            }
        }
    }
    Err(TorError::Protocol(format!(
        "no address in RESOLVE response: {response:?}"
    )))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Exit-hop fingerprint of every BUILT circuit, in the order Tor reports them.
///
/// A `circuit-status` line looks like:
/// `479 BUILT $AA~n1,$BB~n2,$CC~n3 BUILD_FLAGS=... PURPOSE=GENERAL`
/// Only the last hop is the exit. Pure so it is testable without a daemon.
pub fn exit_fingerprints(circuit_status: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in circuit_status.lines() {
        if !line.contains(" BUILT ") {
            continue;
        }
        let Some(path_start) = line.find('$') else {
            continue;
        };
        let path_end = line.find(" BUILD").unwrap_or(line.len());
        let path = &line[path_start..path_end];
        let Some(pos) = path.rfind('$') else {
            continue;
        };
        let fp: String = path[pos + 1..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if fp.len() == 40 && !out.contains(&fp) {
            out.push(fp);
        }
    }
    out
}

/// Parse the relay IP out of an `ns/id/<fpr>` descriptor:
/// `r Unnamed <id> <digest> 2038-01-01 00:00:00 185.34.33.2 31415 0`
/// (after the leading `r ` token, the address is field 5).
pub fn parse_ns_id_ip(ns: &str) -> Option<IpAddr> {
    for line in ns.lines() {
        if let Some(rest) = line.strip_prefix("r ") {
            let fields: Vec<&str> = rest.split_whitespace().collect();
            if fields.len() >= 6 {
                if let Ok(ip) = fields[5].parse::<IpAddr>() {
                    return Some(ip);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circuit_status_yields_the_exit_hop_only() {
        let status = "479 BUILT $1E3E6A44516ADB4AF11584EBFCA2C965F322DE44~JulRelay,\
$1FE6D59BC44493017A8CDE25DF300D08BA80CCDD~Zwo,\
$D581E12AFF25CCC95F22FA20C949571B5A191BD8~NTH111R8 BUILD_FLAGS=NEED_CAPACITY \
PURPOSE=GENERAL TIME_CREATED=2026-10-18T09:36:57\n\
500 EXTENDED $1E3E6A44516ADB4AF11584EBFCA2C965F322DE44~JulRelay PURPOSE=GENERAL\n\
501 BUILT $83F02FD5FEA0B87A6FB18EEC52E3006766E1E92E~Kanellos,\
$9DA5284A51021A711ECAA677C81E5408222B9F2A~Bifrost,\
$C337CD25287841F51726EB3BF33EB7412ACD9DB3~NTH111R3 PURPOSE=GENERAL\n";

        let fps = exit_fingerprints(status);
        assert_eq!(
            fps,
            vec![
                "D581E12AFF25CCC95F22FA20C949571B5A191BD8".to_string(),
                "C337CD25287841F51726EB3BF33EB7412ACD9DB3".to_string(),
            ]
        );
        // EXTENDED lines have no exit hop yet and must be skipped.
        assert!(!fps.contains(&"1E3E6A44516ADB4AF11584EBFCA2C965F322DE44".to_string()));
        assert!(exit_fingerprints("").is_empty());
    }

    #[test]
    fn ns_id_descriptor_carries_the_relay_address() {
        let ns = "r Unnamed 1xscocncfoymQVjhBq13CiEWD+4 OTNHLpjdn9GdwgTeU/AxTyKhsBk \
2038-01-01 00:00:00 185.34.33.2 31415 0\na [2a00:99a0:0:1000::2]:31415\n\
s Exit Fast Guard Running Stable V2Dir Valid\n";
        assert_eq!(
            parse_ns_id_ip(ns),
            Some("185.34.33.2".parse::<IpAddr>().unwrap())
        );
        assert_eq!(parse_ns_id_ip("s Exit Fast\n"), None);
        assert_eq!(parse_ns_id_ip(""), None);
    }

    #[test]
    fn tor_error_display() {
        let e = TorError::ControlPortRefused("conn refused".into());
        assert!(e.to_string().contains("refused"));

        let e = TorError::AuthFailed("bad password".into());
        assert!(e.to_string().contains("auth failed"));

        let e = TorError::NewnymTooFast { wait_ms: 4200 };
        let msg = e.to_string();
        assert!(msg.contains("NEWNYM"));
        assert!(msg.contains("4200"));

        let e = TorError::CircuitBuildFailed;
        assert!(e.to_string().contains("circuit"));

        let e = TorError::DaemonCrashed { pid: 1234 };
        assert!(e.to_string().contains("1234"));

        let e = TorError::NotInstalled;
        assert!(e.to_string().contains("not found"));

        let e = TorError::Io("broken pipe".into());
        assert!(e.to_string().contains("broken pipe"));

        let e = TorError::Protocol("unexpected".into());
        assert!(e.to_string().contains("protocol"));
    }

    #[test]
    fn auth_method_autodetect_is_constructible() {
        let method = AuthMethod::AutoDetect;
        assert!(matches!(method, AuthMethod::AutoDetect));

        let method = AuthMethod::None;
        assert!(matches!(method, AuthMethod::None));

        let method = AuthMethod::Password("secret".into());
        assert!(matches!(method, AuthMethod::Password(_)));

        let method = AuthMethod::Cookie(PathBuf::from("/tmp/cookie"));
        assert!(matches!(method, AuthMethod::Cookie(_)));
    }

    #[test]
    fn circuit_info_is_constructible() {
        let ci = CircuitInfo {
            id: 42,
            status: "BUILT".into(),
            path: vec![
                "guard1".into(),
                "middle2".into(),
                "exit3".into(),
            ],
        };
        assert_eq!(ci.id, 42);
        assert_eq!(ci.status, "BUILT");
        assert_eq!(ci.path.len(), 3);
        assert_eq!(ci.path[2], "exit3");
    }

    #[test]
    fn autodetect_candidates_cover_system_tmp_and_tallow_layouts() {
        let candidates = autodetect_cookie_candidates();
        let strs: Vec<String> =
            candidates.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        // System Tor conventions (Debian /var/run, Arch /run, /var/lib).
        assert!(strs.iter().any(|s| s == "/var/run/tor/control.authcookie"));
        assert!(strs.iter().any(|s| s == "/run/tor/control.authcookie"));
        assert!(strs.iter().any(|s| s == "/var/lib/tor/control_auth_cookie"));
        // The /tmp/tor_data manual-daemon layout used by Tallow ops.
        assert!(
            strs.iter().any(|s| s == "/tmp/tor_data/control_auth_cookie"),
            "AutoDetect must probe /tmp/tor_data/control_auth_cookie, got: {strs:?}"
        );
        // Tallow managed-instance data dir candidates (B2: manager-spawned
        // daemons write their cookie into instance_* dirs, never the
        // /var/run|/var/lib paths the old AutoDetect probed).
        assert!(
            strs.iter().any(|s| s.contains("instance_") && s.ends_with("control_auth_cookie")),
            "AutoDetect must include instance_* cookie paths, got: {strs:?}"
        );
        // Base data dir itself (external daemon run with DataDirectory there).
        assert!(
            strs.iter().any(|s| s.ends_with("/tallow/tor/control_auth_cookie")),
            "AutoDetect must include the tallow base data-dir cookie, got: {strs:?}"
        );
    }

    #[test]
    fn parse_resolve_response_extracts_address() {
        // Multi-line reply: data lines prefixed "250-", final "250 OK".
        let multi = vec![
            "250-example.com=93.184.216.34".to_string(),
            "250 OK".to_string(),
        ];
        let ip = parse_resolve_response(&multi).unwrap();
        assert_eq!(ip.to_string(), "93.184.216.34");

        // One-line reply: "250 hostname=ip".
        let single = vec!["250 example.com=93.184.216.34".to_string()];
        let ip = parse_resolve_response(&single).unwrap();
        assert_eq!(ip.to_string(), "93.184.216.34");

        // Multiple answers, comma separated — first wins.
        let multi_ip = vec![
            "250 example.com=93.184.216.34,2606:2800:220:1:248:1893:25c8:1946"
                .to_string(),
        ];
        let ip = parse_resolve_response(&multi_ip).unwrap();
        assert_eq!(ip.to_string(), "93.184.216.34");
    }

    #[test]
    fn parse_resolve_response_fails_honestly() {
        // Exit refused to resolve (511) — must not fabricate an address.
        let refused =
            vec!["511 DNS resolution failed for example.invalid".to_string()];
        let err = parse_resolve_response(&refused).unwrap_err();
        assert!(err.to_string().contains("RESOLVE failed"));

        // No address lines at all.
        let empty = vec!["250 OK".to_string()];
        let err = parse_resolve_response(&empty).unwrap_err();
        assert!(err.to_string().contains("no address"));
    }

    #[test]
    fn resolve_rejects_unsafe_hostnames() {
        // A hostname with CR/LF would be a control-port injection vector —
        // the guard must reject it before any bytes hit the wire.
        assert!(validate_resolve_hostname("").is_err());
        assert!(validate_resolve_hostname("example.com\r\nSIGNAL NEWNYM").is_err());
        assert!(validate_resolve_hostname("example.com\nSIGNAL NEWNYM").is_err());
        assert!(validate_resolve_hostname("exa mple.com").is_err());
        assert!(validate_resolve_hostname("example.com").is_ok());
    }
}
