//! `tallow.stealth_http` — browser-impersonated HTTP client (TLS/JA3/JA4/HTTP2).
//!
//! Compiled only behind the `stealth-http` cargo feature, which pulls in
//! [`wreq`] (BoringSSL-based, Chrome/Firefox/Safari/Edge TLS fingerprint
//! emulation). This is the P1-1 anti-bot win: the default `http.rs` client is
//! `ureq` (rustls), which leaks a rustls ClientHello that Akamai/Cloudflare
//! flag immediately. `wreq` produces Chrome-identical TLS so the raw HTTP
//! layer can hit Tier-2/3 targets without a browser.
//!
//! Since the 1000x-upgrade HTTP-first unification, the wreq client is also
//! proxy-aware: it honors `TALLOW_PROXY` / `TALLOW_TOR` (via `detect_proxy_url`
//! in `http.rs`) so browser-accurate TLS *and* SOCKS5 routing are finally
//! combined in a single client, instead of being split across ureq (proxy, no
//! fingerprint) and wreq (fingerprint, no proxy).
//!
//! NOTE: building this feature requires `cmake` (BoringSSL via `boring-sys2`).

use std::time::Duration;

/// Map a `tls_profile` name (see `stdlib/tls_profile.rs`) to a wreq emulation.
fn emulation_for(profile: &str) -> wreq_util::Emulation {
    use wreq_util::Emulation;
    match profile {
        "chrome_137" => Emulation::Chrome137,
        "chrome_136" => Emulation::Chrome136,
        "chrome_135" => Emulation::Chrome135,
        "chrome_131" => Emulation::Chrome131,
        "firefox_139" => Emulation::Firefox139,
        "firefox_136" => Emulation::Firefox136,
        "firefox_128" => Emulation::Firefox128,
        "safari_18" => Emulation::Safari18,
        "edge_134" => Emulation::Edge134,
        "edge_131" => Emulation::Edge131,
        _ => Emulation::Chrome136,
    }
}

/// Build a browser-impersonated `wreq` client for the given TLS profile,
/// optionally routing every request through a SOCKS5/HTTP proxy (e.g.
/// `TALLOW_PROXY` or `TALLOW_TOR=1` → `socks5://127.0.0.1:9050`).
///
/// Timeout defaults to 30s; override per-request if needed.
pub fn client(profile: &str, proxy: Option<&str>) -> wreq::Client {
    let mut builder = wreq::Client::builder()
        .emulation(emulation_for(profile))
        .timeout(Duration::from_secs(30));
    if let Some(p) = proxy {
        // `&str` → IntoUrl → IntoProxyScheme → IntoProxy::all (intercepts http+https).
        builder = builder.proxy(p);
    }
    builder
        .build()
        .expect("failed to build wreq stealth client")
}

/// `GET` with browser-impersonated TLS. Returns `(status, body)`.
pub async fn get(
    profile: &str,
    url: &str,
    headers: &[(String, String)],
    proxy: Option<&str>,
) -> Result<(u16, String), String> {
    let c = client(profile, proxy);
    let mut req = c.get(url);
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    let resp = req.send().await.map_err(|e| format!("stealth get: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| format!("stealth body: {e}"))?;
    Ok((status, body))
}

/// `POST` with browser-impersonated TLS. Returns `(status, body)`.
pub async fn post(
    profile: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    proxy: Option<&str>,
) -> Result<(u16, String), String> {
    let c = client(profile, proxy);
    let mut req = c.post(url);
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    let resp = req
        .body(body.to_vec())
        .send()
        .await
        .map_err(|e| format!("stealth post: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| format!("stealth body: {e}"))?;
    Ok((status, body))
}

/// Bridge the async wreq call into the synchronous `.tl` dispatcher.
///
/// Reuses the dedicated browser runtime (see `interp.rs::get_browser_runtime`)
/// so it never nests inside another tokio runtime.
pub fn get_blocking(
    profile: &str,
    url: &str,
    headers: &[(String, String)],
    proxy: Option<&str>,
) -> Result<(u16, String), String> {
    crate::interp::get_browser_runtime().block_on(get(profile, url, headers, proxy))
}

/// Blocking `POST` bridge (see [`get_blocking`]).
pub fn post_blocking(
    profile: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    proxy: Option<&str>,
) -> Result<(u16, String), String> {
    crate::interp::get_browser_runtime().block_on(post(profile, url, headers, body, proxy))
}
