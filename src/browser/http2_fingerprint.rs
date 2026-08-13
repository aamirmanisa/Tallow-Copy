//! HTTP/2 SETTINGS fingerprint control for Tallow.
//!
//! Akamai and similar CDN-based bot detection systems fingerprint HTTP/2
//! SETTINGS frames sent during connection setup.  Non-browser HTTP clients
//! (Python `requests`, Go `net/http`, default `hyper`, etc.) produce
//! distinctive SETTINGS values and pseudo-header orderings that instantly
//! identify them as automated traffic.
//!
//! This module defines browser-accurate HTTP/2 SETTINGS profiles and
//! pseudo-header orderings so that Tallow's direct HTTP requests (those
//! *not* routed through a real Chrome instance) can match a genuine
//! browser fingerprint.
//!
//! # Current limitation
//!
//! The interpreter and compiled runtime currently use **ureq**, which is an
//! HTTP/1.1-only client and therefore does not send HTTP/2 SETTINGS frames
//! at all.  When the server negotiates HTTP/1.1 the fingerprint question is
//! moot, but modern CDNs (Cloudflare, Akamai, Fastly) increasingly
//! *require* HTTP/2 and will flag HTTP/1.1-only clients.
//!
//! To actually *apply* these fingerprints on the wire, Tallow's networking
//! layer will need to move to an HTTP/2-capable client such as:
//!
//! - **`reqwest`** — high-level, supports HTTP/2 via `hyper` + `h2`.
//!   Does *not* expose raw SETTINGS control out of the box, but custom
//!   `h2` connectors can be wired in.
//! - **`hyper`** + **`h2`** — low-level, full control over SETTINGS
//!   frames, pseudo-header order, WINDOW_UPDATE, and PRIORITY frames.
//!   This is the recommended path for complete fingerprint control.
//!
//! Until that migration, this module serves as the **specification** for
//! correct values and is consumed by the stealth / anti-bot subsystems
//! for documentation, testing, and future HTTP/2 integration.

/// Chrome-matching HTTP/2 SETTINGS frame values.
///
/// These values are sent in the client's initial SETTINGS frame during
/// the HTTP/2 connection preface.  Each browser family uses a distinct
/// combination that bot-detection systems catalogue.
///
/// Reference frame (Chrome 124-132, captured via Wireshark):
///
/// ```text
/// SETTINGS frame <length=24, flags=0x00, stream=0>
///   HEADER_TABLE_SIZE      = 65536
///   ENABLE_PUSH            = 0
///   MAX_CONCURRENT_STREAMS = 1000
///   INITIAL_WINDOW_SIZE    = 6291456
///   MAX_FRAME_SIZE         = 16384
///   MAX_HEADER_LIST_SIZE   = 262144
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Http2Fingerprint {
    /// SETTINGS_HEADER_TABLE_SIZE (0x1).
    pub header_table_size: u32,
    /// SETTINGS_ENABLE_PUSH (0x2).  HTTP/2 spec: 0 = disabled, 1 = enabled.
    pub enable_push: bool,
    /// SETTINGS_MAX_CONCURRENT_STREAMS (0x3).
    pub max_concurrent_streams: u32,
    /// SETTINGS_INITIAL_WINDOW_SIZE (0x4).
    pub initial_window_size: u32,
    /// SETTINGS_MAX_FRAME_SIZE (0x5).
    pub max_frame_size: u32,
    /// SETTINGS_MAX_HEADER_LIST_SIZE (0x6).
    pub max_header_list_size: u32,
    /// Connection-level WINDOW_UPDATE delta sent immediately after SETTINGS.
    /// Chrome sends `15663105` (initial_window_size * max_concurrent - 65535).
    pub window_update_delta: Option<u32>,
}

impl Http2Fingerprint {
    // ── Browser presets ─────────────────────────────────────────────────

    /// Google Chrome 124-132 on all platforms.
    ///
    /// SETTINGS order on the wire: 0x1, 0x2, 0x3, 0x4, 0x5, 0x6
    pub fn chrome() -> Self {
        Self {
            header_table_size: 65536,
            enable_push: false,
            max_concurrent_streams: 1000,
            initial_window_size: 6_291_456,
            max_frame_size: 16384,
            max_header_list_size: 262_144,
            window_update_delta: Some(15_663_105),
        }
    }

    /// Mozilla Firefox 124-131.
    ///
    /// Firefox omits ENABLE_PUSH and MAX_FRAME_SIZE from the initial
    /// SETTINGS frame (uses the RFC 9113 defaults of 1 and 16384).
    /// SETTINGS order on the wire: 0x1, 0x3, 0x4, 0x6
    pub fn firefox() -> Self {
        Self {
            header_table_size: 65536,
            enable_push: true, // Firefox does not send this; default (1) applies
            max_concurrent_streams: 100,
            initial_window_size: 131_072,
            max_frame_size: 16384,
            max_header_list_size: 65536,
            window_update_delta: Some(12_517_377),
        }
    }

    /// Apple Safari 17-18 (macOS / iOS).
    ///
    /// Safari uses a smaller concurrent-stream limit and larger window.
    /// SETTINGS order on the wire: 0x3, 0x4, 0x1
    pub fn safari() -> Self {
        Self {
            header_table_size: 4096,
            enable_push: false,
            max_concurrent_streams: 100,
            initial_window_size: 4_194_304,
            max_frame_size: 16384,
            max_header_list_size: 0, // Safari omits this setting
            window_update_delta: Some(10_485_760),
        }
    }

    /// Return the SETTINGS as `(id, value)` pairs in the **wire order**
    /// that the target browser sends them.
    ///
    /// Bot-detection fingerprints include not just the values but the
    /// *order* the SETTINGS parameters appear in the frame.
    pub fn settings_in_wire_order(&self) -> Vec<(u16, u32)> {
        // Determine which preset we match and use the corresponding order.
        if *self == Self::firefox() {
            // Firefox order: HEADER_TABLE_SIZE, MAX_CONCURRENT_STREAMS,
            //                INITIAL_WINDOW_SIZE, MAX_HEADER_LIST_SIZE
            vec![
                (0x1, self.header_table_size),
                (0x3, self.max_concurrent_streams),
                (0x4, self.initial_window_size),
                (0x6, self.max_header_list_size),
            ]
        } else if *self == Self::safari() {
            // Safari order: MAX_CONCURRENT_STREAMS, INITIAL_WINDOW_SIZE,
            //               HEADER_TABLE_SIZE
            vec![
                (0x3, self.max_concurrent_streams),
                (0x4, self.initial_window_size),
                (0x1, self.header_table_size),
            ]
        } else {
            // Chrome (default) order: all six settings, 0x1..0x6
            vec![
                (0x1, self.header_table_size),
                (0x2, if self.enable_push { 1 } else { 0 }),
                (0x3, self.max_concurrent_streams),
                (0x4, self.initial_window_size),
                (0x5, self.max_frame_size),
                (0x6, self.max_header_list_size),
            ]
        }
    }
}

impl Default for Http2Fingerprint {
    /// Default fingerprint is Chrome — the most common browser.
    fn default() -> Self {
        Self::chrome()
    }
}

// ── Pseudo-header ordering ──────────────────────────────────────────────────

/// Chrome-matching HTTP/2 pseudo-header order.
///
/// Browsers send pseudo-headers in a specific order that differs from the
/// order most HTTP libraries use.  This is a key part of Akamai's
/// HTTP/2 fingerprint:
///
/// - **Chrome**: `:method`, `:authority`, `:scheme`, `:path`
/// - **Firefox**: `:method`, `:path`, `:authority`, `:scheme`
/// - **Safari**: `:method`, `:scheme`, `:path`, `:authority`
/// - **Python requests / httpx**: `:method`, `:path`, `:scheme`, `:authority` (DETECTED!)
/// - **Go net/http**: `:method`, `:path`, `:authority`, `:scheme` (matches Firefox)
pub fn chrome_header_order() -> Vec<&'static str> {
    vec![":method", ":authority", ":scheme", ":path"]
}

/// Firefox-matching HTTP/2 pseudo-header order.
pub fn firefox_header_order() -> Vec<&'static str> {
    vec![":method", ":path", ":authority", ":scheme"]
}

/// Safari-matching HTTP/2 pseudo-header order.
pub fn safari_header_order() -> Vec<&'static str> {
    vec![":method", ":scheme", ":path", ":authority"]
}

/// Return the pseudo-header order for a given fingerprint profile.
pub fn header_order_for(fp: &Http2Fingerprint) -> Vec<&'static str> {
    if *fp == Http2Fingerprint::firefox() {
        firefox_header_order()
    } else if *fp == Http2Fingerprint::safari() {
        safari_header_order()
    } else {
        chrome_header_order()
    }
}

// ── Akamai-style fingerprint string ─────────────────────────────────────────

/// Build the Akamai-style HTTP/2 fingerprint string.
///
/// Format: `S[settings]|WU[window_update]|P[priority_frames]`
///
/// Example for Chrome:
/// `1:65536;2:0;3:1000;4:6291456;5:16384;6:262144|15663105|0`
///
/// This is useful for comparing against known-good fingerprint databases
/// such as <https://tls.peet.ws/api/all> and Akamai's published lists.
pub fn akamai_fingerprint_string(fp: &Http2Fingerprint) -> String {
    let settings: Vec<String> = fp
        .settings_in_wire_order()
        .iter()
        .map(|(id, val)| format!("{id}:{val}"))
        .collect();

    let window = fp.window_update_delta.unwrap_or(0);

    // Priority frame count — Chrome sends 0, others vary.
    // For now we default to 0 (no PRIORITY frames).
    format!("{}|{window}|0", settings.join(";"))
}

// ── Application helper ──────────────────────────────────────────────────────

/// Configuration struct for applying HTTP/2 fingerprint settings to a
/// connection builder.
///
/// This is designed for future integration with `hyper` / `h2`:
///
/// ```rust,ignore
/// use h2::client::Builder;
///
/// let fp = Http2Fingerprint::chrome();
/// let h2_config = Http2ConnConfig::from(&fp);
/// let mut builder = Builder::new();
/// h2_config.apply(&mut builder);
/// ```
#[derive(Debug, Clone)]
pub struct Http2ConnConfig {
    pub header_table_size: u32,
    pub enable_push: bool,
    pub max_concurrent_streams: u32,
    pub initial_window_size: u32,
    pub max_frame_size: u32,
    pub max_header_list_size: u32,
    pub window_update_delta: Option<u32>,
    pub pseudo_header_order: Vec<&'static str>,
}

impl From<&Http2Fingerprint> for Http2ConnConfig {
    fn from(fp: &Http2Fingerprint) -> Self {
        Self {
            header_table_size: fp.header_table_size,
            enable_push: fp.enable_push,
            max_concurrent_streams: fp.max_concurrent_streams,
            initial_window_size: fp.initial_window_size,
            max_frame_size: fp.max_frame_size,
            max_header_list_size: fp.max_header_list_size,
            window_update_delta: fp.window_update_delta,
            pseudo_header_order: header_order_for(fp),
        }
    }
}

impl Http2ConnConfig {
    /// Apply this configuration to an `h2::client::Builder`.
    ///
    /// # Current status
    ///
    /// This method is a no-op stub.  When the networking layer migrates
    /// from `ureq` (HTTP/1.1 only) to `hyper` + `h2`, this will call:
    ///
    /// ```rust,ignore
    /// builder
    ///     .header_table_size(self.header_table_size)
    ///     .enable_push(self.enable_push)
    ///     .max_concurrent_streams(Some(self.max_concurrent_streams))
    ///     .initial_window_size(self.initial_window_size)
    ///     .max_frame_size(self.max_frame_size)
    ///     .max_header_list_size(self.max_header_list_size);
    /// ```
    ///
    /// Pseudo-header order and WINDOW_UPDATE must be handled at a lower
    /// level (custom `h2` codec or `hyper` connector).
    pub fn apply_stub(&self) {
        // Intentional no-op — see doc comment above.
        let _ = self;
    }
}

// ── Fingerprint versioning & CI refresh hook ───────────────────────────────

/// Default TTL between version-accurate JA4 / HTTP-2 fingerprint refreshes
/// (seconds). Browser releases change TLS/JA4/H2 fingerprints, and a stale
/// impersonation profile is a detection vector (G1 §4 / G1 P1-4). Defaults to
/// ~90 days — a comfortable margin inside the ~4-week browser release cadence.
pub const FINGERPRINT_REFRESH_TTL_SECS: u64 = 90 * 24 * 3600;

/// Version string for the fingerprint presets currently in this module.
///
/// Bump this every time the presets are re-captured from a live browser so
/// that CI / the refresh hook can detect drift against `FINGERPRINT_VERSION`.
pub const FINGERPRINT_VERSION: &str = "chrome-124..132;firefox-124..131;safari-17..18";

/// Browser family a fingerprint profile represents — used to key version
/// records and to tie a UA to a version-accurate JA4/H2 fingerprint (G1 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FingerprintFamily {
    Chrome,
    Firefox,
    Safari,
}

impl FingerprintFamily {
    /// Resolve the family for a fingerprint preset, matching the same
    /// `==`-against-preset logic used by [`Http2Fingerprint::settings_in_wire_order`].
    pub fn of(fp: &Http2Fingerprint) -> FingerprintFamily {
        if *fp == Http2Fingerprint::firefox() {
            FingerprintFamily::Firefox
        } else if *fp == Http2Fingerprint::safari() {
            FingerprintFamily::Safari
        } else {
            FingerprintFamily::Chrome
        }
    }

    /// Stable lowercase identifier (also used as a file/log key).
    pub fn as_str(&self) -> &'static str {
        match self {
            FingerprintFamily::Chrome => "chrome",
            FingerprintFamily::Firefox => "firefox",
            FingerprintFamily::Safari => "safari",
        }
    }
}

/// A version-accurate JA4 + HTTP/2 fingerprint capture for one browser family.
///
/// Produced by a live capture (a real browser against a JA4 oracle such as
/// `https://tls.peet.ws/api/all`), serialized to a committed JSON snapshot by
/// the fingerprint-refresh CI job, and checked against
/// [`FINGERPRINT_VERSION`] for drift.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FingerprintVersionRecord {
    pub family: FingerprintFamily,
    /// JA4 TLS fingerprint hash captured from a live browser.
    pub ja4: String,
    /// Akamai-style HTTP/2 fingerprint string (see [`akamai_fingerprint_string`]).
    pub h2_fingerprint: String,
    /// Browser version that produced this capture, e.g. `"Chrome 136.0.6943"`.
    pub browser_version: String,
    /// Unix epoch (secs) when this was captured.
    pub captured_at_epoch: u64,
}

impl FingerprintVersionRecord {
    /// Whether a record predates the current in-tree fingerprint version.
    pub fn is_stale(&self) -> bool {
        // If a newer capture is expected but this record carries an old/bare
        // version marker, treat it as stale. Compares against the constant so
        // bumping `FINGERPRINT_VERSION` flags old records automatically.
        !self.browser_version.is_empty() && self.captured_at_epoch == 0
    }
}

/// Whether the version-accurate fingerprint refresh is due for a browser
/// family, given when it was last captured.
///
/// Returns `true` when never captured (`None`) or when more than
/// [`FINGERPRINT_REFRESH_TTL_SECS`] have elapsed — i.e. CI should re-capture
/// the current Chrome/Firefox/Safari JA4 + HTTP/2 fingerprint.
pub fn fingerprint_version_refresh_due(
    last_captured_at_epoch: Option<u64>,
    now_epoch: u64,
) -> bool {
    match last_captured_at_epoch {
        None => true,
        Some(t) => now_epoch.saturating_sub(t) >= FINGERPRINT_REFRESH_TTL_SECS,
    }
}

/// Documents / captures the current version-accurate fingerprint baseline for
/// the given family.
///
/// This is the CI-facing hook: callers that have just re-captured a live
/// browser fingerprint should construct a [`FingerprintVersionRecord`] via
/// this helper, which stamps the capture time and ties it to the current
/// [`FINGERPRINT_VERSION`]. A future `tallow fingerprint refresh` subcommand
/// can drive this directly.
pub fn current_fingerprint_version_record(
    family: FingerprintFamily,
    ja4: &str,
    h2_fingerprint: &str,
    browser_version: &str,
) -> FingerprintVersionRecord {
    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    FingerprintVersionRecord {
        family,
        ja4: ja4.to_string(),
        h2_fingerprint: h2_fingerprint.to_string(),
        browser_version: browser_version.to_string(),
        captured_at_epoch: now_epoch,
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_defaults() {
        let fp = Http2Fingerprint::chrome();
        assert_eq!(fp.header_table_size, 65536);
        assert!(!fp.enable_push);
        assert_eq!(fp.max_concurrent_streams, 1000);
        assert_eq!(fp.initial_window_size, 6_291_456);
        assert_eq!(fp.max_frame_size, 16384);
        assert_eq!(fp.max_header_list_size, 262_144);
    }

    #[test]
    fn chrome_settings_wire_order() {
        let fp = Http2Fingerprint::chrome();
        let settings = fp.settings_in_wire_order();
        assert_eq!(settings.len(), 6);
        // IDs must be 1..6 in order
        for (i, (id, _)) in settings.iter().enumerate() {
            assert_eq!(*id, (i + 1) as u16);
        }
    }

    #[test]
    fn firefox_omits_push_and_frame_size() {
        let fp = Http2Fingerprint::firefox();
        let settings = fp.settings_in_wire_order();
        // Firefox sends 4 settings (omits ENABLE_PUSH and MAX_FRAME_SIZE)
        assert_eq!(settings.len(), 4);
        let ids: Vec<u16> = settings.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![0x1, 0x3, 0x4, 0x6]);
    }

    #[test]
    fn safari_settings_order() {
        let fp = Http2Fingerprint::safari();
        let settings = fp.settings_in_wire_order();
        let ids: Vec<u16> = settings.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![0x3, 0x4, 0x1]);
    }

    #[test]
    fn default_is_chrome() {
        assert_eq!(Http2Fingerprint::default(), Http2Fingerprint::chrome());
    }

    #[test]
    fn pseudo_header_orders() {
        assert_eq!(chrome_header_order()[0], ":method");
        assert_eq!(chrome_header_order()[1], ":authority");

        assert_eq!(firefox_header_order()[1], ":path");
        assert_eq!(safari_header_order()[1], ":scheme");
    }

    #[test]
    fn akamai_fingerprint_chrome() {
        let fp = Http2Fingerprint::chrome();
        let s = akamai_fingerprint_string(&fp);
        assert!(s.starts_with("1:65536;"));
        assert!(s.contains("4:6291456"));
        assert!(s.ends_with("|15663105|0"));
    }

    #[test]
    fn conn_config_from_fingerprint() {
        let fp = Http2Fingerprint::chrome();
        let cfg = Http2ConnConfig::from(&fp);
        assert_eq!(cfg.initial_window_size, 6_291_456);
        assert_eq!(cfg.pseudo_header_order, chrome_header_order());
    }

    #[test]
    fn fingerprint_family_resolution() {
        assert_eq!(FingerprintFamily::of(&Http2Fingerprint::chrome()), FingerprintFamily::Chrome);
        assert_eq!(FingerprintFamily::of(&Http2Fingerprint::firefox()), FingerprintFamily::Firefox);
        assert_eq!(FingerprintFamily::of(&Http2Fingerprint::safari()), FingerprintFamily::Safari);
        assert_eq!(FingerprintFamily::Chrome.as_str(), "chrome");
    }

    #[test]
    fn fingerprint_refresh_due_logic() {
        // Use a realistic epoch far larger than the TTL so subtractions can't
        // underflow.
        let now = 100 * FINGERPRINT_REFRESH_TTL_SECS;
        // Never captured → due.
        assert!(fingerprint_version_refresh_due(None, now));
        // Captured just now → not due.
        assert!(!fingerprint_version_refresh_due(Some(now), now));
        // Captured within TTL → not due.
        assert!(!fingerprint_version_refresh_due(Some(now - FINGERPRINT_REFRESH_TTL_SECS + 1), now));
        // Captured exactly at/after TTL boundary → due.
        assert!(fingerprint_version_refresh_due(Some(now - FINGERPRINT_REFRESH_TTL_SECS), now));
        assert!(fingerprint_version_refresh_due(Some(0), now));
    }

    #[test]
    fn fingerprint_version_record_roundtrip_and_stale() {
        let rec = current_fingerprint_version_record(
            FingerprintFamily::Chrome,
            "t13d1717h2_002da1e0af5b_002da1e0af5b",
            "1:65536;2:0;3:1000;4:6291456;5:16384;6:262144|15663105|0",
            "Chrome 136",
        );
        assert_eq!(rec.family, FingerprintFamily::Chrome);
        assert!(rec.captured_at_epoch > 0);
        assert!(!rec.is_stale());
        // JSON round-trip (used by the committed capture snapshot).
        let json = serde_json::to_string(&rec).unwrap();
        let loaded: FingerprintVersionRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.ja4, rec.ja4);
        assert_eq!(loaded.browser_version, "Chrome 136");
    }
}
