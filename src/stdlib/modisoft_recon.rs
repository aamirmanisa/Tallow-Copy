//! Standard library: `tallow.modisoft_recon` — READ-ONLY Modisoft estate
//! deep-dive recon (module C, wave9).
//!
//! Estate-recon surface that encodes the wave9 `a2_autharch` playbook
//! (artifacts/modisoft/wave9_2026-09-05/agents/a2_autharch/REPORT.md §1) as a
//! Tallow module. It answers four deep-dive questions about the Modisoft
//! estate (modisoft.com + cartzie.com host families) with public, keyless,
//! GET-only traffic:
//!
//!   1. `estate_hosts()` — curated host manifest (families + roles, including
//!      the dead / misclassified CT slots so later dives skip them).
//!   2. `ct_hosts(domain)` — fresh crt.sh subdomain enumeration (deduped,
//!      sorted, wildcard entries dropped).
//!   3. `probe(url, path?)` / `routes(url, paths)` — HTTP fingerprints and a
//!      batch GET route oracle. This is the a2 discriminator technique:
//!      405 = POST-only route exists (login published), 404 = no route,
//!      200-login-HTML = SPA catch-all, 302 Location = redirect gate
//!      (e.g. legacy MVC 302 → /account/logon, or logged-out cartzie 302 → /).
//!   4. `flight(url)` — Next.js RSC flight probe (`RSC: 1`,
//!      `Accept: text/x-component`) used to read the server-rendered
//!      tenant/apiBaseUrl payload on the public login HTML.
//!   5. `wayback_cdx(domain, limit?)` — Wayback CDX row dump for a domain
//!      (historical page/slot discovery).
//!   6. `tls_peer(host, port?)` / `content_digest(url)` / `dns_records(name,
//!      type?)` / `openapi_surface(url)` — cryptographic provenance: live TLS
//!      parameters + certificate-chain SHA-256 + real WebPKI verdict, artefact
//!      digests, DoH records, and a normalized OpenAPI operation inventory.
//!      These read public handshake/HTTP data only; no key material is
//!      reachable from a client handshake and none is ever produced.
//!
//! # 🔴 READ-ONLY POLICY (non-negotiable — do not bypass)
//!
//! This module issues **GET requests only**. It never POSTs, never submits
//! credentials, never triggers OTP/email side effects, never touches login,
//! signup, recover-account, refresh-token or any authenticated route, and
//! never writes anything anywhere. Every function below is a passive reader:
//! the route oracle is a *GET* oracle on purpose — the whole point of the
//! a2 technique is that a **GET** against a POST-only route returns 405, and
//! that 405 *is* the finding; we never send the POST itself. Red surfaces
//! from REPORT §4 (R1–R11: credential submission, account creation, OTP,
//! SToken flows, anonymous-leak SAS write-capable endpoints) are **never**
//! exercised by this module — they are annotated in `estate_hosts()` output
//! (roles `dead`, `misclassified`, `anon-leak`, `collector`) so drivers can
//! route *around* them, not into them.
//!
//! # Conventions
//!
//! - Functions return the **raw JSON body as a `String`** (gama_api /
//!   modisoft precedent); `.tl` consumers call `.parse_json()` on it.
//! - Every network call is paced through `GOV_MODISOFT_RECON`, a
//!   process-wide token bucket (default 2 rps; override with
//!   `TALLOW_MODISOFT_RECON_RPS`, read once at first use). `routes()` adds a
//!   hard 400 ms minimum gap between path GETs (a2 probe pacing) on top of
//!   the governor. `ct_hosts` / `wayback_cdx` route through
//!   `http::governed_get` (backoff + jitter + retry on 429/5xx);
//!   `probe` / `routes` / `flight` use a single-attempt governed GET so a
//!   transient 502 keeps its fingerprint semantics (retrying would mask the
//!   WAF/origin signal we are fingerprinting).
//! - Fingerprint responses are NOT serde-revalidated into typed structs (they
//!   are unstructured server output by design); the module still validates
//!   every *envelope* it returns and only `ct_hosts` / `wayback_cdx` bodies
//!   (crt.sh/Wayback JSON) are shape-checked.
//! - Error contract (stable prefixes for `.tl` matching):
//!     `modisoft_recon:http:<status>`  non-200 after retries (ct/wayback)
//!     `modisoft_recon:net:<cause>`     persistent transport failure
//!     `modisoft_recon:shape:<detail>`  upstream body did not match shape
//!     `modisoft_recon:param:<detail>`  caller-side argument problem
//!
//! # Test seam
//!
//! `FETCH_OVERRIDE` (module-private, no-op outside `#[cfg(test)]`) swaps the
//! transport for a caller-supplied `fn(&str, &[(String, String)]) -> …` so
//! unit tests exercise probe/routes/flight against inline fixtures with zero
//! network. Unit tests never touch the live network or the governor.
//!
//! # Plan provenance
//!
//! Wave9 module C (estate deep-dive recon). Knowledge base: a2_autharch
//! REPORT §1 + the wave8 estate host triage doc
//! (~/.hermes/skills/…/estate-hosts-credential-surfaces.md). Only public
//! GET-only reads; rate ceiling is deliberate politeness (crt.sh is flaky —
//! see governed retries — Wayback wants ≤1 rps-ish).

use super::StdlibResult;
use super::http::RateGovernor;
use crate::interp::Value;
use regex::Regex;
use serde_json::{json, Value as JsonValue};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ureq::ResponseExt;

// =====================================================================
// Constants
// =====================================================================

/// Pinned desktop UA — matches the Chrome-136-class UA used by the
/// wave-7/8/9 capture tooling (and the sibling `tallow.modisoft` module).
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
(KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

/// Retry ceiling for `governed_get`-backed calls (crt.sh/Wayback): crt.sh
/// serves nginx 502s on some pulls (observed wave8), so retries earn their
/// keep there. Fingerprint calls (probe/routes/flight) deliberately do NOT
/// retry — a 5xx is itself a fingerprint.
const MAX_RETRIES: u32 = 3;

/// Standard probe paths for a first-pass route oracle (a2 AUTH_DEFAULTS).
/// Used by `routes()` when no path list is supplied.
const AUTH_DEFAULT_PATHS: &[&str] = &[
    "/",
    "/swagger/v1/swagger.json",
    "/swagger/index.html",
    "/health",
    "/api-docs",
    "/login",
    "/account/login",
    "/Account/LogIn",
    "/account/logon",
];

/// Maximum paths accepted per `routes()` call (batch cap — a2 pacing keeps
/// each path ≥ 400 ms apart, so 25 paths ≈ 10 s minimum at the ceiling).
const ROUTE_MAX_PATHS: usize = 25;

/// Minimum inter-request gap inside one `routes()` batch, in milliseconds
/// (a2 wave-9 probe pacing; the governor may impose a *larger* gap at low
/// rps, this is the floor).
const ROUTE_MIN_GAP_MS: u128 = 400;

/// `probe()` body head length (chars, control chars stripped).
const PROBE_HEAD_CHARS: usize = 300;

/// `routes()` hint length (chars) — first 120 chars of a body head, or a
/// redirect Location line.
const ROUTE_HINT_CHARS: usize = 120;

/// `flight()` returns at most this many chars of the RSC body.
const FLIGHT_MAX_BODY_CHARS: usize = 20_000;

/// `wayback_cdx` default + ceiling for `limit`.
const WAYBACK_DEFAULT_LIMIT: i128 = 200;
const WAYBACK_MAX_LIMIT: i128 = 5_000;

/// Redirect ceiling for fingerprint GETs that must land on the final URL
/// (probe / flight). `routes()` uses 0 redirects so 301/302 responses stay
/// visible — the Location header IS the discriminator there.
const FOLLOW_REDIRECTS: u32 = 5;

// =====================================================================
// Rate governor + HTTP plumbing
// =====================================================================

/// Effective rps for the recon governor: `TALLOW_MODISOFT_RECON_RPS` if set
/// to a sane positive value, else the 2.0 default. Read once at first use.
fn gov_recon_rps() -> f64 {
    std::env::var("TALLOW_MODISOFT_RECON_RPS")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|r| r.is_finite() && *r > 0.0 && *r <= 20.0)
        .unwrap_or(2.0)
}

/// Process-wide token bucket pacing every `tallow.modisoft_recon` network
/// call. Shares `http::RateGovernor` semantics with `tallow.modisoft` /
/// `tallow.http` governors.
static GOV_MODISOFT_RECON: LazyLock<Mutex<RateGovernor>> =
    LazyLock::new(|| Mutex::new(RateGovernor::new(gov_recon_rps())));

/// Build a ureq agent mirroring `http.rs::build_agent` / the modisoft agent:
/// same per-phase timeouts, optional `TALLOW_PROXY`/`TALLOW_TOR` proxy
/// support, `http_status_as_error(false)` (4xx/5xx arrive as ordinary
/// responses so we can fingerprint their bodies — the a2 route oracle needs
/// the 404/405 page content, not an error), and `max_redirects` redirection.
fn recon_agent(max_redirects: u32) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_per_call(Some(Duration::from_secs(30)))
        .timeout_resolve(Some(Duration::from_secs(10)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_send_request(Some(Duration::from_secs(10)))
        .timeout_send_body(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .max_redirects(max_redirects)
        .https_only(false);
    if let Some(url) = super::http::detect_proxy_url() {
        if let Ok(proxy) = ureq::Proxy::new(&url) {
            builder = builder.proxy(Some(proxy));
        }
    }
    builder.build().new_agent()
}

/// Agent that follows redirects (probe / flight land on the final URL and
/// report it). Pooled process-wide.
static AGENT_FOLLOW: LazyLock<ureq::Agent> =
    LazyLock::new(|| recon_agent(FOLLOW_REDIRECTS));

/// Agent with redirects disabled (routes(): 301/302/303/307/308 must surface
/// as responses — the Location header is the login-gate discriminator).
static AGENT_NOFOLLOW: LazyLock<ureq::Agent> = LazyLock::new(|| recon_agent(0));

/// One full HTTP response captured for fingerprinting.
#[derive(Debug, Clone)]
struct ReconResp {
    status: u16,
    /// Raw body as lossy UTF-8 (fingerprinting never needs exact bytes).
    body: String,
    /// Raw byte length of the body as received (before lossy conversion).
    len: usize,
    /// Headers with lower-cased names (server / content-type / location
    /// lookups are case-insensitive in practice).
    headers: Vec<(String, String)>,
    /// Final URL after redirects (equal to the request URL when none).
    final_url: String,
}

impl ReconResp {
    /// First value for `name` (lower-cased, last-wins on duplicates).
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Copy response headers into `(lowercased_name, value)` pairs — replica of
/// the pattern in `http.rs::collect_response_headers` (private there).
fn collect_headers(resp: &ureq::http::Response<ureq::Body>) -> Vec<(String, String)> {
    resp.headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_ascii_lowercase(),
                value.to_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

/// Capture a ureq response into a [`ReconResp`]: headers first (borrowed),
/// then body bytes (consumed), final URL via the `ureq::ResponseExt::get_uri`
/// extension (this is the redirected-to URI when redirects were followed).
fn capture(resp: ureq::http::Response<ureq::Body>) -> ReconResp {
    let status = resp.status().as_u16();
    let headers = collect_headers(&resp);
    let final_url = resp.get_uri().to_string();
    let bytes = resp.into_body().read_to_vec().unwrap_or_default();
    let len = bytes.len();
    ReconResp {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
        len,
        headers,
        final_url,
    }
}

/// Test seam: when set, every fingerprint GET (probe/routes/flight) is
/// served by this function instead of the network. No-op outside tests —
/// production code never sets it. The governor is skipped while it is
/// active, so unit tests stay offline *and* instant.
type FetchFn = fn(&str, &[(String, String)]) -> Result<ReconResp, String>;
static FETCH_OVERRIDE: Mutex<Option<FetchFn>> = Mutex::new(None);

/// Standard GET headers for fingerprinting: browser UA + JSON/HTML accept.
fn fp_headers() -> Vec<(String, String)> {
    vec![
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), "*/*".to_string()),
    ]
}

/// One paced, single-attempt fingerprint GET.
///
/// `follow = true` follows redirects up to [`FOLLOW_REDIRECTS`] hops and
/// reports the final URL; `follow = false` leaves 3xx visible (routes).
///
/// Errors (transport-level only, `modisoft_recon:net:` prefix): DNS failure,
/// connect refused/timeout, TLS failure, governor-independent. HTTP
/// statuses — 200, 301, 404, 405, 429, 502, … — are NEVER errors here; the
/// status code is part of the fingerprint and always returned in-band.
fn fp_get(url: &str, headers: &[(String, String)], follow: bool) -> Result<ReconResp, String> {
    if let Some(fetch) = *FETCH_OVERRIDE.lock().unwrap() {
        return fetch(url, headers);
    }
    // Pace through the process-wide governor BEFORE opening the socket.
    GOV_MODISOFT_RECON.lock().unwrap().wait();
    let agent = if follow {
        AGENT_FOLLOW.clone()
    } else {
        AGENT_NOFOLLOW.clone()
    };
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    match req.call() {
        Ok(resp) => Ok(capture(resp)),
        // http_status_as_error(false) makes 4xx/5xx arrive as Ok above; this
        // arm is belt-and-braces for any status the config cannot influence.
        Err(ureq::Error::StatusCode(code)) => Ok(ReconResp {
            status: code,
            body: String::new(),
            len: 0,
            headers: Vec::new(),
            final_url: url.to_string(),
        }),
        Err(e) => Err(net_err(&format!("{url}: {e}"))),
    }
}

/// Governed, retried GET wrapper for the JSON APIs (crt.sh / Wayback):
/// routes through `http::governed_get` (backoff+jitter on 429/5xx) and the
/// recon governor. Returns the raw body only for a final 200.
fn gov_json_get(url: &str) -> Result<String, String> {
    let headers: Vec<(String, String)> = vec![
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), "application/json".to_string()),
    ];
    let (status, body, _retries, rate_limited) =
        super::http::governed_get(url, &headers, &GOV_MODISOFT_RECON, MAX_RETRIES)
            .map_err(|e| net_err(&e))?;
    if rate_limited {
        return Err(http_err(429, url));
    }
    if status != 200 {
        return Err(http_err(status, url));
    }
    Ok(body)
}

// =====================================================================
// Cryptographic provenance + contract extraction (2026-10-21)
// =====================================================================
//
// These four functions answer "is this surface what it claims to be, and
// what does it promise?" without ever touching key material:
//
//   tls_peer(host, port?)      live TLS handshake → negotiated version /
//                              cipher / ALPN + SHA-256 of every certificate
//                              in the chain, and whether the chain validates
//                              against the Mozilla root store. Public
//                              handshake data only; private key material is
//                              not reachable from a client handshake.
//   content_digest(url)        GET a public artefact and hash it (SHA-256)
//                              so a later reader can prove the bytes did not
//                              change between observations.
//   dns_records(name, type?)   DoH JSON lookup (A/AAAA/CNAME/MX/TXT/NS/CAA)
//                              — records, not resolver opinions.
//   openapi_surface(url)       fetch an OpenAPI/Swagger document and reduce
//                              it to an inventory: operations by method,
//                              declared auth per operation, request content
//                              types, security-scheme NAMES (never values).
//
// The module never extracts, guesses or replays credentials. A spec's
// auth-scheme entry is a declaration ("this route expects a header"), not a
// secret, and the digest functions hash public bytes only.

/// SHA-256 of a byte slice, lowercase hex.
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// What the verifier captured during a handshake.
#[derive(Debug, Default, Clone)]
struct TlsCapture {
    leaf_sha256: Option<String>,
    leaf_len: usize,
    chain: Vec<(String, usize)>,
    validated: bool,
    validation_error: Option<String>,
}

/// Delegating verifier: captures the presented chain, then runs the REAL
/// WebPKI verification so the result still means something. Returning
/// `Ok` unconditionally would turn "validated" into a constant `true`.
#[derive(Debug)]
struct CapturingVerifier {
    inner: Arc<dyn rustls::client::danger::ServerCertVerifier>,
    state: Mutex<TlsCapture>,
}

impl rustls::client::danger::ServerCertVerifier for CapturingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        intermediates: &[rustls::pki_types::CertificateDer<'_>],
        server_name: &rustls::pki_types::ServerName<'_>,
        ocsp_response: &[u8],
        now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        {
            let mut st = self.state.lock().unwrap();
            st.leaf_sha256 = Some(sha256_hex(end_entity.as_ref()));
            st.leaf_len = end_entity.as_ref().len();
            st.chain = intermediates
                .iter()
                .map(|c| (sha256_hex(c.as_ref()), c.as_ref().len()))
                .collect();
        }
        let result =
            self.inner
                .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);
        let mut st = self.state.lock().unwrap();
        match &result {
            Ok(_) => {
                st.validated = true;
                st.validation_error = None;
            }
            Err(e) => {
                st.validated = false;
                st.validation_error = Some(format!("{e}"));
            }
        }
        result
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

/// Handshake timeout for `tls_peer`.
const TLS_TIMEOUT: Duration = Duration::from_secs(10);

/// One live TLS handshake against a public endpoint.
fn tls_inspect(host: &str, port: u16) -> serde_json::Value {
    let mut out = json!({"host": host, "port": port, "status": "OK"});

    let addrs: Vec<SocketAddr> = match (host, port).to_socket_addrs() {
        Ok(iter) => iter.collect(),
        Err(e) => {
            out["status"] = json!("ERR");
            out["error"] = json!(net_err(&format!("resolve {host}:{port}: {e}")));
            return out;
        }
    };
    let addr = match addrs.first() {
        Some(a) => *a,
        None => {
            out["status"] = json!("ERR");
            out["error"] = json!(net_err(&format!("resolve {host}:{port}: no address")));
            return out;
        }
    };
    out["addr"] = json!(addr.to_string());

    let _ = rustls::crypto::ring::default_provider().install_default();

    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let inner: Arc<dyn rustls::client::danger::ServerCertVerifier> =
        match rustls::client::WebPkiServerVerifier::builder(Arc::new(roots)).build() {
            Ok(v) => v,
            Err(e) => {
                out["status"] = json!("ERR");
                out["error"] = json!(format!("modisoft_recon:tls: verifier build: {e}"));
                return out;
            }
        };

    let verifier = Arc::new(CapturingVerifier {
        inner,
        state: Mutex::new(TlsCapture::default()),
    });

    let mut config = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_no_client_auth();
    // Offer ALPN explicitly. Without this the client proposes nothing and
    // `alpn` comes back null for every peer — which reads as "server offers
    // no ALPN" when it is really "we never asked".
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    let server_name = match rustls::pki_types::ServerName::try_from(host.to_string()) {
        Ok(n) => n,
        Err(e) => {
            out["status"] = json!("ERR");
            out["error"] = json!(param_err(&format!("host: invalid server name: {e}")));
            return out;
        }
    };

    let mut sock = match TcpStream::connect_timeout(&addr, TLS_TIMEOUT) {
        Ok(s) => s,
        Err(e) => {
            out["status"] = json!("ERR");
            out["error"] = json!(net_err(&format!("connect {addr}: {e}")));
            return out;
        }
    };
    let _ = sock.set_read_timeout(Some(TLS_TIMEOUT));
    let _ = sock.set_write_timeout(Some(TLS_TIMEOUT));

    let mut conn = match rustls::ClientConnection::new(Arc::new(config), server_name) {
        Ok(c) => c,
        Err(e) => {
            out["status"] = json!("ERR");
            out["error"] = json!(format!("modisoft_recon:tls: client conn: {e}"));
            return out;
        }
    };

    let handshake = conn.complete_io(&mut sock);
    let capture = verifier.state.lock().unwrap().clone();

    out["handshake_ok"] = json!(handshake.is_ok());
    if let Err(e) = &handshake {
        out["handshake_error"] = json!(format!("{e}"));
    }
    out["validated"] = json!(capture.validated);
    out["validation_error"] = json!(capture.validation_error);
    out["leaf_sha256"] = json!(capture.leaf_sha256);
    out["leaf_bytes"] = json!(capture.leaf_len);
    out["chain"] = json!(capture
        .chain
        .iter()
        .map(|(digest, len)| json!({"sha256": digest, "bytes": len}))
        .collect::<Vec<_>>());

    out["tls_version"] = json!(conn.protocol_version().map(|v| format!("{v:?}")));
    out["cipher_suite"] = json!(conn
        .negotiated_cipher_suite()
        .map(|cs| format!("{:?}", cs.suite())));
    out["alpn"] = json!(conn
        .alpn_protocol()
        .map(|p| String::from_utf8_lossy(p).to_string()));

    out
}

/// `tls_peer(host, port?) -> String` (JSON).
fn tls_peer(args: Vec<Value>) -> StdlibResult {
    let host = arg_string(&args, 0, "host")?.trim().to_string();
    validate_domain(&host)?;
    let port = arg_int_opt(&args, 1, "port")?.unwrap_or(443);
    if !(1..=65535).contains(&port) {
        return Err(param_err("port: must be 1..=65535"));
    }
    Ok(Value::String(tls_inspect(&host, port as u16).to_string()))
}

/// `content_digest(url) -> String` (JSON).
fn content_digest(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?.trim().to_string();
    validate_http_url(&url)?;
    match fp_get(&url, &fp_headers(), true) {
        Ok(resp) => {
            let ct = resp.header("content-type").unwrap_or("").to_string();
            let server = resp.header("server").unwrap_or("").to_string();
            Ok(Value::String(
                json!({
                    "url": url,
                    "final_url": resp.final_url,
                    "status": resp.status,
                    "content_type": ct,
                    "server_header": server,
                    "bytes": resp.len,
                    "sha256": sha256_hex(resp.body.as_bytes()),
                })
                .to_string(),
            ))
        }
        Err(e) => Ok(Value::String(
            json!({"url": url, "status": "ERR", "error": e}).to_string(),
        )),
    }
}

/// Record types accepted by `dns_records`.
const DNS_TYPES: &[&str] = &["A", "AAAA", "CNAME", "MX", "TXT", "NS", "CAA", "SRV", "SOA"];

/// `dns_records(name, type?) -> String` (JSON).
///
/// DoH via Cloudflare's JSON API — a plain GET, so it rides the same governor
/// and proxy configuration as the rest of the module.
fn dns_records(args: Vec<Value>) -> StdlibResult {
    let name = arg_string(&args, 0, "name")?.trim().to_string();
    validate_domain(&name)?;
    let requested = arg_string_opt(&args, 1, "type")?
        .unwrap_or_else(|| "A".to_string())
        .to_uppercase();
    if !DNS_TYPES.contains(&requested.as_str()) {
        return Err(param_err(&format!(
            "type: '{requested}' not in {DNS_TYPES:?}"
        )));
    }

    let url = format!(
        "https://cloudflare-dns.com/dns-query?name={name}&type={requested}"
    );
    let headers = vec![
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), "application/dns-json".to_string()),
    ];

    match fp_get(&url, &headers, true) {
        Ok(resp) => {
            let doc: serde_json::Value = match serde_json::from_str(&resp.body) {
                Ok(v) => v,
                Err(e) => {
                    return Ok(Value::String(
                        json!({
                            "name": name, "type": requested, "status": "ERR",
                            "error": shape_err(&format!("DoH body is not JSON: {e}"))
                        })
                        .to_string(),
                    ));
                }
            };
            let answers = doc
                .get("Answer")
                .and_then(|v| v.as_array())
                .map(|rows| {
                    rows.iter()
                        .map(|a| {
                            json!({
                                "name": a.get("name"),
                                "type": a.get("type"),
                                "ttl": a.get("TTL"),
                                "data": a.get("data"),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Ok(Value::String(
                json!({
                    "name": name,
                    "type": requested,
                    "status": doc.get("Status").and_then(|v| v.as_i64()).unwrap_or(-1),
                    "answers": answers,
                })
                .to_string(),
            ))
        }
        Err(e) => Ok(Value::String(
            json!({"name": name, "type": requested, "status": "ERR", "error": e}).to_string(),
        )),
    }
}

/// HTTP methods an OpenAPI path item may declare.
const OPENAPI_METHODS: &[&str] = &[
    "get", "put", "post", "delete", "patch", "head", "options", "trace",
];

/// `openapi_surface(url) -> String` (JSON).
///
/// Reduces a published OpenAPI/Swagger document to an inventory a human can
/// act on: which operations exist, which of them are reads, which declare
/// auth, and which content types they accept. Security-scheme NAMES and
/// header names are reported; no credential values exist in a spec and none
/// are ever produced here.
fn openapi_surface(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?.trim().to_string();
    validate_http_url(&url)?;

    let resp = match fp_get(&url, &fp_headers(), true) {
        Ok(r) => r,
        Err(e) => {
            return Ok(Value::String(
                json!({"url": url, "status": "ERR", "error": e}).to_string(),
            ));
        }
    };
    if resp.status != 200 {
        return Ok(Value::String(
            json!({
                "url": url, "status": "ERR",
                "error": http_err(resp.status, &url)
            })
            .to_string(),
        ));
    }
    match serde_json::from_str::<serde_json::Value>(&resp.body) {
        Ok(doc) => Ok(Value::String(
            openapi_summarise(&doc, &url, &resp.body).to_string(),
        )),
        Err(e) => Ok(Value::String(
            json!({
                "url": url, "status": "ERR",
                "error": shape_err(&format!("spec body is not JSON: {e}"))
            })
            .to_string(),
        )),
    }
}

/// Pure summariser: document in, inventory out. Split from the fetch so the
/// classification is unit-testable without a transport (and without racing
/// the shared fixture seam).
fn openapi_summarise(doc: &serde_json::Value, url: &str, body: &str) -> serde_json::Value {
    let scheme_names: Vec<serde_json::Value> = doc
        .pointer("/components/securitySchemes")
        .and_then(|v| v.as_object())
        .map(|map| {
            map.iter()
                .map(|(name, scheme)| {
                    json!({
                        "name": name,
                        "type": scheme.get("type"),
                        "in": scheme.get("in"),
                        "header": scheme.get("name"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut operations: Vec<serde_json::Value> = Vec::new();
    let mut reads = 0usize;
    let mut writes = 0usize;
    if let Some(paths) = doc.get("paths").and_then(|v| v.as_object()) {
        for (path, item) in paths {
            for method in OPENAPI_METHODS {
                let Some(op) = item.get(*method) else { continue };
                let is_read = *method == "get" || *method == "head";
                if is_read {
                    reads += 1;
                } else {
                    writes += 1;
                }
                let content_types: Vec<String> = op
                    .pointer("/requestBody/content")
                    .and_then(|v| v.as_object())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let summary = op
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(160)
                    .collect::<String>();
                operations.push(json!({
                    "method": method.to_uppercase(),
                    "path": path,
                    "operation_id": op.get("operationId"),
                    "summary": summary,
                    "auth_declared": op.get("security").is_some(),
                    "request_content_types": content_types,
                }));
            }
        }
    }

    json!({
        "url": url,
        "status": "OK",
        "spec_version": doc.get("openapi").or_else(|| doc.get("swagger")),
        "title": doc.pointer("/info/title"),
        "api_version": doc.pointer("/info/version"),
        "servers": doc.get("servers"),
        "host": doc.get("host"),
        "base_path": doc.get("basePath"),
        "global_security": doc.get("security"),
        "security_schemes": scheme_names,
        "counts": {"operations": operations.len(), "reads": reads, "writes": writes},
        "operations": operations,
        "sha256": sha256_hex(body.as_bytes()),
    })
}

// =====================================================================
// Evidence hygiene and provenance helpers
// =====================================================================

/// Permission letters accepted in an Azure SAS `sp=` claim.
const SAS_PERMS: &[(char, &str)] = &[
    ('r', "read"),
    ('a', "add"),
    ('c', "create"),
    ('w', "write"),
    ('d', "delete"),
    ('l', "list"),
    ('t', "tag"),
    ('i', "immutable"),
    ('m', "move"),
    ('e', "execute"),
    ('o', "ownership"),
    ('p', "permissions"),
];

/// One redaction rule: a named class, its matcher, and the replacement.
struct RedactRule {
    label: &'static str,
    re: Regex,
    rep: &'static str,
}

/// Ordered redaction rules. `sas_signature` runs first so a signed URL loses
/// its credential before the generic key/value rule can capture the whole
/// query string.
static REDACT_RULES: LazyLock<Vec<RedactRule>> = LazyLock::new(|| {
    let mk = |label: &'static str, pat: &str, rep: &'static str| RedactRule {
        label,
        re: Regex::new(pat).expect("static redaction pattern"),
        rep,
    };
    vec![
        mk(
            "sas_signature",
            r"(?i)([?&;]sig=)[A-Za-z0-9%+/_=\-]+",
            "${1}[REDACTED]",
        ),
        mk(
            "bearer_token",
            r"(?i)(bearer\s+)[A-Za-z0-9\-._~+/]{8,}=*",
            "${1}[REDACTED]",
        ),
        mk(
            "jwt",
            r"\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{4,}\b",
            "[REDACTED_JWT]",
        ),
        mk(
            "aws_key",
            r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
            "[REDACTED_AWS_KEY]",
        ),
        mk(
            "api_key",
            r"\bsk-[A-Za-z0-9_\-]{16,}\b",
            "[REDACTED_API_KEY]",
        ),
        mk(
            "github_token",
            r"\bgh[pousr]_[A-Za-z0-9]{20,}\b",
            "[REDACTED_GITHUB_TOKEN]",
        ),
        mk(
            "credential_pair",
            r#"(?i)((?:api[_-]?key|access[_-]?token|auth[_-]?token|client[_-]?secret|password|passwd|secret)["']?\s*[:=]\s*["']?)([A-Za-z0-9\-._~+/]{6,})"#,
            "${1}[REDACTED]",
        ),
        mk("email", r"\b[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}\b", "[EMAIL]"),
        mk(
            "phone",
            r"\+?\b1?[\s.\-]?\(?\d{3}\)?[\s.\-]?\d{3}[\s.\-]?\d{4}\b",
            "[PHONE]",
        ),
    ]
});

/// Scrub every credential and personal-data class out of `input`.
///
/// Returns the redacted text plus per-class hit counts so an evidence file can
/// state *what* was removed without ever storing it.
fn redact_text(input: &str) -> (String, Vec<(&'static str, usize)>) {
    let mut out = input.to_string();
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for rule in REDACT_RULES.iter() {
        let hits = rule.re.find_iter(&out).count();
        if hits > 0 {
            out = rule.re.replace_all(&out, rule.rep).into_owned();
            counts.push((rule.label, hits));
        }
    }
    (out, counts)
}

/// `redact_artifact(text) -> String` (JSON) — make a capture safe to share.
fn redact_artifact(args: Vec<Value>) -> StdlibResult {
    let text = arg_string(&args, 0, "text")?;
    let (clean, counts) = redact_text(&text);
    let mut by_class = serde_json::Map::new();
    let mut total = 0usize;
    for (label, n) in counts {
        by_class.insert(label.to_string(), json!(n));
        total += n;
    }
    Ok(Value::String(
        json!({
            "status": "OK",
            "bytes_in": text.len(),
            "bytes_out": clean.len(),
            "redactions": total,
            "by_class": by_class,
            "redacted": clean,
        })
        .to_string(),
    ))
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Hinnant's algorithm).
fn civil_to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 7_194_68
}

fn days_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

/// Parse an Azure SAS timestamp (`2028-05-31T21:00:00Z`, percent-encoded ok).
fn sas_day(ts: &str) -> Option<i64> {
    let decoded = urlencoding::decode(ts)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| ts.to_string());
    let date = decoded.split('T').next()?;
    let mut it = date.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    Some(civil_to_days(y, m, d))
}

/// Summarise a signed URL **without fetching it**: what the credential covers,
/// for how long, and which dangerous permissions it carries.
fn sas_summarise(url: &str) -> JsonValue {
    let Some((base, query)) = url.split_once('?') else {
        return json!({"url": url, "status": "NOT_SIGNED", "detail": "no query string"});
    };
    let mut pairs: Vec<(String, String)> = Vec::new();
    for kv in query.split('&') {
        let Some((k, v)) = kv.split_once('=') else { continue };
        let decoded = urlencoding::decode(v)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| v.to_string());
        pairs.push((k.to_ascii_lowercase(), decoded));
    }
    let get = |name: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let sp = get("sp").unwrap_or_default();
    let sig = get("sig");
    let permissions: Vec<&str> = sp
        .chars()
        .filter_map(|c| {
            SAS_PERMS
                .iter()
                .find(|(letter, _)| *letter == c)
                .map(|(_, word)| *word)
        })
        .collect();
    let unknown: String = sp
        .chars()
        .filter(|c| !SAS_PERMS.iter().any(|(letter, _)| letter == c))
        .collect();

    let after_scheme = base.split_once("://").map(|(_, rest)| rest).unwrap_or(base);
    let mut host_and_rest = after_scheme.splitn(2, '/');
    let host = host_and_rest.next().unwrap_or("");
    let rest = host_and_rest.next().unwrap_or("");
    let (container, blob) = match rest.split_once('/') {
        Some((c, b)) => (c, b),
        None => (rest, ""),
    };

    let resource = get("sr").unwrap_or_default();
    let container_scope = resource.eq_ignore_ascii_case("c");
    let expiry = get("se");
    let days_remaining = expiry.as_deref().and_then(sas_day).map(|d| d - days_now());

    let mut risk: Vec<&str> = Vec::new();
    if container_scope {
        risk.push("container_scope_not_blob");
    }
    if permissions.contains(&"list") {
        risk.push("enumerate_every_blob_under_scope");
    }
    if permissions.contains(&"write") || permissions.contains(&"create") || permissions.contains(&"add") {
        risk.push("can_write");
    }
    if permissions.contains(&"delete") {
        risk.push("can_delete");
    }
    if permissions.contains(&"permissions") || permissions.contains(&"ownership") {
        risk.push("can_change_acl");
    }
    if days_remaining.unwrap_or(0) > 365 {
        risk.push("long_lived_over_one_year");
    }

    json!({
        "status": "OK",
        "scheme_host": host,
        "service": if host.contains(".blob.") { "blob" }
                   else if host.contains(".file.") { "file" }
                   else if host.contains(".queue.") { "queue" }
                   else if host.contains(".table.") { "table" }
                   else { "unknown" },
        "account": host.split('.').next().unwrap_or(""),
        "container": container,
        "blob": blob,
        "resource_scope": resource,
        "container_scope": container_scope,
        "permissions_raw": sp,
        "permissions": permissions,
        "unrecognised_permission_letters": unknown,
        "start": get("st"),
        "expiry": expiry,
        "expiry_version": get("sv"),
        "days_remaining": days_remaining,
        "sig_present": sig.is_some(),
        "sig_len": sig.map(|s| s.len()).unwrap_or(0),
        "risk": risk,
    })
}

/// `sas_parse(url) -> String` (JSON) — document a leaked SAS without using it.
fn sas_parse(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?.trim().to_string();
    validate_http_url(&url)?;
    Ok(Value::String(sas_summarise(&url).to_string()))
}

/// Collect a `Value::Array` of strings.
fn arg_strings(args: &[Value], idx: usize, name: &str) -> Result<Vec<String>, String> {
    let Some(Value::Array(items)) = args.get(idx) else {
        return Err(param_err(&format!("{name}: expected an array of strings")));
    };
    items
        .iter()
        .map(|v| match v {
            Value::String(s) => Ok(s.clone()),
            _ => Err(param_err(&format!("{name}: every item must be a string"))),
        })
        .collect()
}

/// `cert_siblings(hosts) -> String` (JSON) — group hosts by leaf certificate.
fn cert_siblings(args: Vec<Value>) -> StdlibResult {
    let hosts = arg_strings(&args, 0, "hosts")?;
    if hosts.is_empty() {
        return Err(param_err("hosts: at least one host is required"));
    }
    let mut errors: Vec<JsonValue> = Vec::new();
    let mut leaves: Vec<(String, JsonValue)> = Vec::new();
    for host in hosts.iter().take(200) {
        let host = host.trim();
        if let Err(e) = validate_domain(host) {
            errors.push(json!({"host": host, "error": e}));
            continue;
        }
        let info = tls_inspect(host, 443);
        match info.get("leaf_sha256").and_then(|v| v.as_str()) {
            Some(digest) if !digest.is_empty() => leaves.push((digest.to_string(), info)),
            _ => errors.push(json!({
                "host": host,
                "error": info.get("error").cloned().unwrap_or(json!("no certificate captured")),
            })),
        }
    }

    let mut order: Vec<String> = Vec::new();
    let mut groups: std::collections::HashMap<String, Vec<JsonValue>> =
        std::collections::HashMap::new();
    for (digest, info) in leaves.iter() {
        if !groups.contains_key(digest) {
            order.push(digest.clone());
        }
        groups.entry(digest.clone()).or_default().push(json!({
            "host": info.get("host"),
            "validated": info.get("validated"),
            "tls_version": info.get("tls_version"),
            "alpn": info.get("alpn"),
        }));
    }

    let grouped: Vec<JsonValue> = order
        .iter()
        .map(|digest| {
            let members = groups.get(digest).cloned().unwrap_or_default();
            let validated = members
                .iter()
                .filter(|m| m.get("validated") == Some(&json!(true)))
                .count();
            json!({
                "leaf_sha256": digest,
                "host_count": members.len(),
                "validated_count": validated,
                "shared": members.len() > 1,
                "members": members,
            })
        })
        .collect();

    Ok(Value::String(
        json!({
            "status": "OK",
            "hosts_requested": hosts.len(),
            "hosts_with_certificate": leaves.len(),
            "distinct_leaf_certificates": grouped.len(),
            "shared_certificate_groups": grouped.iter().filter(|g| g.get("shared") == Some(&json!(true))).count(),
            "groups": grouped,
            "errors": errors,
        })
        .to_string(),
    ))
}

/// Operation keys (`METHOD /path`) declared by an OpenAPI document.
fn spec_operations(doc: &JsonValue) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    if let Some(paths) = doc.get("paths").and_then(|v| v.as_object()) {
        for (path, item) in paths {
            let Some(obj) = item.as_object() else { continue };
            for method in obj.keys() {
                if OPENAPI_METHODS.contains(&method.as_str()) {
                    out.insert(format!("{} {}", method.to_uppercase(), path));
                }
            }
        }
    }
    out
}

fn scheme_names(doc: &JsonValue) -> std::collections::BTreeSet<String> {
    doc.pointer("/components/securitySchemes")
        .and_then(|v| v.as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

/// Pure spec diff so it can be tested without a network.
fn spec_diff(a: &JsonValue, b: &JsonValue) -> JsonValue {
    let ops_a = spec_operations(a);
    let ops_b = spec_operations(b);
    let added: Vec<&String> = ops_b.difference(&ops_a).collect();
    let removed: Vec<&String> = ops_a.difference(&ops_b).collect();
    let schemes_a = scheme_names(a);
    let schemes_b = scheme_names(b);

    json!({
        "operations_a": ops_a.len(),
        "operations_b": ops_b.len(),
        "added": added.iter().take(200).map(|s| s.to_string()).collect::<Vec<_>>(),
        "removed": removed.iter().take(200).map(|s| s.to_string()).collect::<Vec<_>>(),
        "added_count": added.len(),
        "removed_count": removed.len(),
        "global_security_a": a.get("security"),
        "global_security_b": b.get("security"),
        "security_schemes_added": schemes_b.difference(&schemes_a).cloned().collect::<Vec<_>>(),
        "security_schemes_removed": schemes_a.difference(&schemes_b).cloned().collect::<Vec<_>>(),
        "api_version_a": a.pointer("/info/version"),
        "api_version_b": b.pointer("/info/version"),
        "identical_operation_set": ops_a == ops_b,
    })
}

/// `spec_drift(url_a, url_b) -> String` (JSON) — what differs between two
/// published OpenAPI documents (staging vs production, before vs after).
fn spec_drift(args: Vec<Value>) -> StdlibResult {
    let url_a = arg_string(&args, 0, "url_a")?.trim().to_string();
    let url_b = arg_string(&args, 1, "url_b")?.trim().to_string();
    validate_http_url(&url_a)?;
    validate_http_url(&url_b)?;

    let fetch = |url: &str| -> Result<(JsonValue, String), String> {
        let resp = fp_get(url, &fp_headers(), true)?;
        if resp.status != 200 {
            return Err(format!("modisoft_recon:http:{} {url}", resp.status));
        }
        let doc: JsonValue = serde_json::from_str(&resp.body)
            .map_err(|e| shape_err(&format!("{url}: not JSON: {e}")))?;
        Ok((doc, resp.body))
    };

    let (doc_a, body_a) = fetch(&url_a)?;
    let (doc_b, body_b) = fetch(&url_b)?;
    let sum_a = openapi_summarise(&doc_a, &url_a, &body_a);
    let sum_b = openapi_summarise(&doc_b, &url_b, &body_b);

    Ok(Value::String(
        json!({
            "status": "OK",
            "a": sum_a,
            "b": sum_b,
            "drift": spec_diff(&doc_a, &doc_b),
        })
        .to_string(),
    ))
}

/// Pure status-diff core for `route_delta`.
fn route_delta_rows(rows: &[(String, u16, String, u16, String)]) -> JsonValue {
    let mut changed: Vec<JsonValue> = Vec::new();
    let mut same = 0usize;
    for (path, sa, ha, sb, hb) in rows {
        if sa == sb && ha == hb {
            same += 1;
            continue;
        }
        changed.push(json!({
            "path": path,
            "a": {"status": sa, "hint": ha},
            "b": {"status": sb, "hint": hb},
            "status_changed": sa != sb,
        }));
    }
    json!({
        "paths": rows.len(),
        "identical": same,
        "changed": changed.len(),
        "changes": changed,
    })
}

/// `route_delta(base_a, base_b, paths) -> String` (JSON) — the same path list
/// against two hosts, reported only where they disagree.
fn route_delta(args: Vec<Value>) -> StdlibResult {
    let base_a = arg_string(&args, 0, "base_a")?.trim().to_string();
    let base_b = arg_string(&args, 1, "base_b")?.trim().to_string();
    validate_http_url(&base_a)?;
    validate_http_url(&base_b)?;
    let paths = arg_paths_opt(&args, 2, "paths")?.ok_or_else(|| param_err("paths: required"))?;
    if paths.is_empty() {
        return Err(param_err("paths: at least one path is required"));
    }

    let mut rows: Vec<(String, u16, String, u16, String)> = Vec::new();
    for path in paths.iter().take(200) {
        let url_a = join_base_path(&base_a, path);
        let url_b = join_base_path(&base_b, path);
        let resp_a = fp_get(&url_a, &fp_headers(), false)?;
        let resp_b = fp_get(&url_b, &fp_headers(), false)?;
        rows.push((
            path.clone(),
            resp_a.status,
            route_hint(&resp_a),
            resp_b.status,
            route_hint(&resp_b),
        ));
    }

    Ok(Value::String(
        json!({
            "status": "OK",
            "base_a": base_a,
            "base_b": base_b,
            "delta": route_delta_rows(&rows),
        })
        .to_string(),
    ))
}

/// Evaluate transport-security headers — pure, so it is testable offline.
fn header_policy_eval(status: u16, headers: &[(String, String)]) -> JsonValue {
    let h = |name: &str| {
        headers
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let hsts = h("strict-transport-security");
    let csp = h("content-security-policy");
    let xfo = h("x-frame-options");
    let acao = h("access-control-allow-origin");

    let max_age = hsts.as_deref().and_then(|v| {
        v.split(';')
            .find_map(|p| p.trim().strip_prefix("max-age=").and_then(|n| n.trim().parse::<u64>().ok()))
    });

    let cookies: Vec<JsonValue> = headers
        .iter()
        .filter(|(k, _)| k == "set-cookie")
        .map(|(_, v)| {
            let lower = v.to_ascii_lowercase();
            json!({
                "name": v.split_once('=').map(|(n, _)| n.trim()).unwrap_or(""),
                "secure": lower.contains("secure"),
                "http_only": lower.contains("httponly"),
                "same_site": lower.split("samesite=").nth(1)
                    .map(|s| s.split(';').next().unwrap_or("").trim().to_string()),
            })
        })
        .collect();

    let mut missing: Vec<&str> = Vec::new();
    if hsts.is_none() { missing.push("strict-transport-security"); }
    if csp.is_none() { missing.push("content-security-policy"); }
    if xfo.is_none() { missing.push("x-frame-options"); }
    if h("x-content-type-options").is_none() { missing.push("x-content-type-options"); }
    if h("referrer-policy").is_none() { missing.push("referrer-policy"); }
    if h("permissions-policy").is_none() { missing.push("permissions-policy"); }

    let mut weak: Vec<&str> = Vec::new();
    if let Some(c) = csp.as_deref() {
        if c.contains("unsafe-inline") { weak.push("csp_unsafe_inline"); }
        if c.contains("unsafe-eval") { weak.push("csp_unsafe_eval"); }
    }
    if matches!(max_age, Some(0)) { weak.push("hsts_max_age_zero"); }
    if max_age.unwrap_or(0) < 15_768_000 && max_age.is_some() {
        weak.push("hsts_under_six_months");
    }
    if acao.as_deref() == Some("*") { weak.push("cors_wildcard"); }
    for cookie in cookies.iter() {
        if cookie.get("secure") != Some(&json!(true)) { weak.push("cookie_without_secure"); }
        if cookie.get("http_only") != Some(&json!(true)) { weak.push("cookie_without_httponly"); }
    }

    json!({
        "status": "OK",
        "http_status": status,
        "hsts": hsts,
        "hsts_max_age": max_age,
        "content_security_policy": csp,
        "x_frame_options": xfo,
        "x_content_type_options": h("x-content-type-options"),
        "referrer_policy": h("referrer-policy"),
        "permissions_policy": h("permissions-policy"),
        "access_control_allow_origin": acao,
        "server": h("server"),
        "x_powered_by": h("x-powered-by"),
        "cookies": cookies,
        "missing": missing,
        "weak": weak,
        "missing_count": missing.len(),
    })
}

/// `header_policy(url) -> String` (JSON) — one GET, transport-security verdict.
fn header_policy(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?.trim().to_string();
    validate_http_url(&url)?;
    match fp_get(&url, &fp_headers(), true) {
        Ok(resp) => Ok(Value::String(
            json!({
                "url": url,
                "final_url": resp.final_url,
                "policy": header_policy_eval(resp.status, &resp.headers),
            })
            .to_string(),
        )),
        Err(e) => Ok(Value::String(
            json!({"url": url, "status": "ERR", "error": e}).to_string(),
        )),
    }
}

// =====================================================================
// Dispatch
// =====================================================================

/// Dispatch a `tallow.modisoft_recon.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "estate_hosts" => Some(estate_hosts(args)),
        "ct_hosts" => Some(ct_hosts(args)),
        "probe" => Some(probe(args)),
        "routes" => Some(routes(args)),
        "flight" => Some(flight(args)),
        "wayback_cdx" => Some(wayback_cdx(args)),
        "tls_peer" => Some(tls_peer(args)),
        "content_digest" => Some(content_digest(args)),
        "dns_records" => Some(dns_records(args)),
        "openapi_surface" => Some(openapi_surface(args)),
        "redact_artifact" => Some(redact_artifact(args)),
        "sas_parse" => Some(sas_parse(args)),
        "cert_siblings" => Some(cert_siblings(args)),
        "spec_drift" => Some(spec_drift(args)),
        "route_delta" => Some(route_delta(args)),
        "header_policy" => Some(header_policy(args)),
        _ => None,
    }
}

/// No method calls are defined on modisoft_recon values.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

/// Known-function table (gama_api parity).
pub fn is_known_function(function: &str) -> bool {
    matches!(
        function,
        "estate_hosts"
            | "ct_hosts"
            | "probe"
            | "routes"
            | "flight"
            | "wayback_cdx"
            | "tls_peer"
            | "content_digest"
            | "dns_records"
            | "openapi_surface"
            | "redact_artifact"
            | "sas_parse"
            | "cert_siblings"
            | "spec_drift"
            | "route_delta"
            | "header_policy"
    )
}

// =====================================================================
// Error contract helpers
// =====================================================================

/// `modisoft_recon:http:<status>` — server answered non-200 after retries
/// (ct_hosts / wayback_cdx only; fingerprint calls report status in-band).
fn http_err(status: u16, url: &str) -> String {
    format!("modisoft_recon:http:{status}: {url}")
}

/// `modisoft_recon:net:<cause>` — persistent transport-level failure.
fn net_err(cause: &str) -> String {
    format!("modisoft_recon:net: {cause}")
}

/// `modisoft_recon:shape:<detail>` — upstream body did not match the
/// documented shape (crt.sh HTML-on-error, Wayback non-JSON, …).
fn shape_err(detail: &str) -> String {
    format!("modisoft_recon:shape: {detail}")
}

/// `modisoft_recon:param:<detail>` — caller-side argument problem.
fn param_err(detail: &str) -> String {
    format!("modisoft_recon:param: {detail}")
}

// =====================================================================
// Argument extraction helpers (all errors carry `modisoft_recon:param:`)
// =====================================================================

/// Required String at `idx` (missing / Nil / non-String → Err).
fn arg_string(args: &[Value], idx: usize, name: &str) -> Result<String, String> {
    match args.get(idx) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(Value::Nil) => Err(param_err(&format!("{name}: missing at index {idx}"))),
        Some(_) => Err(param_err(&format!("{name}: expected String at index {idx}"))),
        None => Err(param_err(&format!("{name}: missing at index {idx}"))),
    }
}

/// Optional String at `idx` (missing or Nil → Ok(None)).
fn arg_string_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<String>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(param_err(&format!(
            "{name}: expected String at index {idx}"
        ))),
    }
}

/// Optional Int at `idx` (missing or Nil → Ok(None)).
fn arg_int_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<i128>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(param_err(&format!("{name}: expected Int at index {idx}"))),
    }
}

/// Optional `[String]` path list at `idx`. Accepts a missing/Nil argument or
/// an empty array and returns `Ok(None)` (callers substitute the
/// [`AUTH_DEFAULT_PATHS`] defaults); any non-String element is a param error.
fn arg_paths_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<Vec<String>>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                match item {
                    Value::String(s) => out.push(s.clone()),
                    _ => {
                        return Err(param_err(&format!(
                            "{name}[{i}]: expected String, got a different type"
                        )))
                    }
                }
            }
            if out.is_empty() {
                Ok(None)
            } else {
                Ok(Some(out))
            }
        }
        Some(_) => Err(param_err(&format!(
            "{name}: expected an array of Strings at index {idx}"
        ))),
    }
}

/// Silent clamp into `lo..=hi`.
fn clamp(v: i128, lo: i128, hi: i128) -> i128 {
    v.max(lo).min(hi)
}

// =====================================================================
// Pure URL / text helpers
// =====================================================================

/// Accept an absolute http(s) URL for fingerprinting: proper scheme, no
/// whitespace/control characters, sane length. Rejects everything else as a
/// caller bug (never lets a caller smuggle `file:`, `ftp:`, whitespace etc.
/// into the transport).
fn validate_http_url(url: &str) -> Result<(), String> {
    let ok = (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= 4096
        && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if ok {
        Ok(())
    } else {
        Err(param_err(&format!(
            "url: '{url}' is not an absolute http(s) URL"
        )))
    }
}

/// Validate a bare domain/host for crt.sh / Wayback queries: letters,
/// digits, dots, hyphens and underscores only; one dot required; no scheme,
/// port, path, query or fragment (those are caller bugs, not values we
/// silently encode).
fn validate_domain(domain: &str) -> Result<(), String> {
    if domain.is_empty() || domain.len() > 253 {
        return Err(param_err("domain: must be 1..=253 chars"));
    }
    let ok = domain.contains('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(param_err(&format!(
            "domain: '{domain}' is not a bare hostname (scheme/port/path not allowed)"
        )))
    }
}

/// Validate one route path for the oracle: non-empty, no protocol-relative
/// `//` prefix, not an absolute URL, no fragment, no whitespace/control
/// chars, sane length. Query strings ARE allowed (some probes need them),
/// which is why only `#`/whitespace/absolute-ness are policed.
fn validate_path(path: &str) -> Result<(), String> {
    let lower = path.to_ascii_lowercase();
    let ok = !path.is_empty()
        && path.len() <= 2000
        && !path.starts_with("//")
        && !lower.starts_with("http://")
        && !lower.starts_with("https://")
        && !path.contains('#')
        && !path.chars().any(|c| c.is_whitespace() || c.is_control());
    if ok {
        Ok(())
    } else {
        Err(param_err(&format!("path: '{path}' is not a valid route path")))
    }
}

/// Join a base URL and a route path: trims leading slashes from the path and
/// guarantees exactly one slash between base and path.
fn join_base_path(base: &str, path: &str) -> String {
    let p = path.trim_start_matches('/');
    if base.ends_with('/') {
        format!("{base}{p}")
    } else {
        format!("{base}/{p}")
    }
}

/// `body` with control characters stripped, truncated to `max` chars.
/// Fingerprint head/hint snippets must be JSON-safe and log-safe.
fn head_stripped(body: &str, max: usize) -> String {
    body.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

/// Extract the document `<title>` (case-insensitive, tolerates attributes,
/// multiline bodies, and a missing closing tag) from arbitrary HTML. Returns
/// None when no title is present. No regex crate needed — a linear scan for
/// the `<title …>` … `</title>` window is exactly as robust here.
fn title_from_html(html: &str) -> Option<String> {
    let low = html.to_ascii_lowercase();
    let start = low.find("<title")?;
    let gt = low[start..].find('>')? + start;
    let after = gt + 1;
    let end = low[after..]
        .find("</title")
        .map(|i| after + i)
        .unwrap_or(low.len());
    let raw: String = html[after..end]
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let t = raw.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.chars().take(200).collect())
    }
}

// =====================================================================
// estate_hosts() — curated estate manifest
// =====================================================================

/// Curated Modisoft estate host manifest. Columns:
/// `(host, family, role, note)` — note is emitted only when non-empty.
///
/// Roles are the deep-dive routing vocabulary:
///   root/marketing/woocommerce/legal      core public web
///   front-{prod,preprod,dev}              SPA dashboards
///   api-{prod,preprod,dev}                *back microservices / gateways
///   merchant-api / mvc-logon / consumer-api / tallyquick-web / collector
///   anon-leak                             anonymous admin exposure (vendor-notify,
///                                         GET-only — see READ-ONLY policy)
///   dead / misclassified                  skip in future dives (role filter)
///
/// Evidence: a2_autharch REPORT §1 (wave9) + wave8 estate host triage
/// (estate-hosts-credential-surfaces.md). Hosts NOT characterized anywhere
/// (e.g. insights1/insights2 legacy siblings, fuel/retail/service/wholesale
/// fws-* slots, grafana/swag/auth names seen in CT) are deliberately absent —
/// `ct_hosts()` is the discovery path for those; this manifest only carries
/// hosts with a known role or a known dead/misclassified status.
#[rustfmt::skip]
const ESTATE_ROWS: &[(&str, &str, &str, &str)] = &[
    // ── core (modisoft.com public web) ────────────────────────────────────
    ("modisoft.com",                 "core",   "root",       "Cloudflare; exit-IP-reputation block to some tooling (wave8 Camoufox dig)"),
    ("www.modisoft.com",             "core",   "marketing",  "Cloudflare marketing front; same exit-IP-rep block as apex"),
    ("shop.modisoft.com",            "core",   "woocommerce","Gecko/gecko5 theme hardware storefront; no credential relevance"),
    ("legal.modisoft.com",           "core",   "legal",      "serves /cartzie_terms + /cartzie_privacy; served WITHOUT Cloudflare"),

    // ── insights (new-gen dashboards + account-service gateways) ──────────
    ("insightsn.modisoft.com",       "insights","front-prod", "Next.js App Router (Turbopack) SPA behind CF; tenant key 'insights'; /account/login 200; SPA catch-all 200 on unknown paths incl. /api/*"),
    ("insights1n.modisoft.com",      "insights","front-preprod", "preprod Insights SPA (a2 §1.1)"),
    ("insights2n.modisoft.com",      "insights","front-dev",  "dev Insights SPA (a2 §1.1)"),
    ("fwsweb2n.modisoft.com",        "insights","front-dev-fws", "unified back-office app (tenant 'default') on the dev API tier, embeds FWS retail modules (a2 §1.1)"),
    ("insightsbackn.modisoft.com",   "insights","api-prod",   "account-service microservices behind Azure Front Door; GET /account-service/api/login -> 405 = POST-only login route published (a2 §1.1 live probe)"),
    ("insights1backn.modisoft.com",  "insights","api-preprod","preprod account-service gateway (AFD)"),
    ("insights2backn.modisoft.com",  "insights","api-dev",    "dev account-service gateway (AFD)"),

    // ── crm (adjacent same-platform family) ───────────────────────────────
    ("crmn.modisoft.com",            "crm",    "front-prod",  "Next.js (webpack) SPA; login at /login ONLY (/account/login 404)"),
    ("crm1n.modisoft.com",           "crm",    "front-preprod", "preprod CRM SPA"),
    ("crm2n.modisoft.com",           "crm",    "front-dev",   "a2 §1.2 header only; NOT in wave8 CT pull — verify before deep-dive"),
    ("crmbackn.modisoft.com",        "crm",    "api-prod",    "account-service variant; conditional 2FA (VerifyCode); GET GetLoginPageAdBannerUrl is the only anonymous account-service path"),
    ("crm1backn.modisoft.com",       "crm",    "api-preprod", "preprod CRM account-service"),
    ("crm2backn.modisoft.com",       "crm",    "api-dev",     "a2 §1.2 header only; NOT in wave8 CT pull — verify before deep-dive"),
    ("crm.modisoft.com",             "crm",    "legacy-front","legacy CRM host; /admin /desk routes (wave8 estate doc)"),
    ("crm1.modisoft.com",            "crm",    "legacy-front","legacy CRM sibling host (wave8 estate doc)"),

    // ── legacy back-office / merchant API ─────────────────────────────────
    ("insights.modisoft.com",        "legacy", "mvc-logon",   "iOS Back Office era ASP.NET MVC/IIS; every path 302 -> /account/logon; /signalr/negotiate 200 anonymous; ebSetup GetStoreNameByModiSoftID name oracle (unauth GET)"),
    ("back6.modisoft.com",           "legacy", "merchant-api","LIVE SToken envelope host (ASP.NET Web API/IIS); catch-all 200 {IsSuccess:false,Message:'Server Error',SToken:''}; /store/SaveOrder 401; NOT a dead slot despite the back-family CT name"),

    // ── cartzie (consumer loyalty) ────────────────────────────────────────
    ("cartzie.com",                  "cartzie","web",         "storefront/locator public; guest session cookies; /home/order + /Home/Profile 302 -> / when logged out"),
    ("back1.cartzie.com",            "cartzie","consumer-api","consumer SToken API family (~108 /SignOn/* methods); guest-only reads only — credentialed methods are red (R8)"),

    // ── TallyQuick web ────────────────────────────────────────────────────
    ("tq.modisoft.com",              "tq",     "tallyquick-web", "JS shim -> index.html?ReturnUrl=%2FHome%2FSelectStore; leaks retired *.modisoft.net portal family (pos/echecks/clock) — NXDOMAIN"),

    // ── mpos / cls / digitmenu microservices (prod+dev+preprod *back) ─────
    ("mposapiprodback.modisoft.com", "mpos",   "api-prod",    "mobile-POS API; AFD allowlist 404 on every path incl. /health,/swagger; likely mirrors back6 /Store/* SToken contract (same 2.78 line)"),
    ("mposapidevback.modisoft.com",  "mpos",   "api-dev",     "mobile-POS API dev; istio-envoy route-miss 404 on every path"),
    ("mposapiback1n.modisoft.com",   "mpos",   "api-preprod", "mobile-POS API preprod; 404 on every path"),
    ("clsapiprodback.modisoft.com",  "cls",    "api-prod",    "client-service; /health 200 {status:healthy,service:client-service}; everything else 404"),
    ("clsapidevback.modisoft.com",   "cls",    "api-dev",     "client-service dev; /health 200"),
    ("clsapiback1n.modisoft.com",    "cls",    "api-preprod", "client-service preprod; /health 200"),
    ("digitmenuapiprodback.modisoft.com","digitmenu","api-prod", "digital-menu-service; /health 200 {status:healthy,service:digital-menu-service}"),
    ("digitmenuapidevback.modisoft.com","digitmenu","api-dev", "digital-menu-service dev; /health 200"),
    ("digitmenuapiback1n.modisoft.com","digitmenu","api-preprod", "digital-menu-service preprod; /health 200"),

    // ── observability ─────────────────────────────────────────────────────
    ("observ.modisoft.com",          "observ", "collector",   "Go telemetry collector; /collect is POST-only — this module NEVER POSTs (policy), listed so drivers route around it"),

    // ── AI services siblings (wave8 estate doc; GET-fingerprint only) ─────
    ("aiinvoiceprodback.modisoft.com","ai-services","api-prod", "invoice parser; anonymous multipart UPLOAD surface — GET-only policy: fingerprint, never upload"),
    ("aiinvoicedevback.modisoft.com", "ai-services","api-dev",  "invoice parser dev (as above)"),
    ("aiinvoiceback1n.modisoft.com",  "ai-services","api-preprod", "invoice parser preprod (as above)"),
    ("aisunnyprodback.modisoft.com",  "ai-services","api-prod",  "'sunny' service — unclassified (wave8 estate doc)"),
    ("aisunnydevback.modisoft.com",   "ai-services","api-dev",   "'sunny' service dev — unclassified"),
    ("aisunnyback1n.modisoft.com",    "ai-services","api-preprod", "'sunny' service preprod — unclassified"),

    // ── anonymous admin-data exposure (vendor-notify; NOT a credential src) ──
    ("ai-theft-detection-dev.modisoft.com","anon-leak","anon-leak","admin API exposure: /admin-dashboard/api/v1/* + /admin-cashier/api/v1/* 200 with only ?store_id= scoping, incl. Azure Blob SAS video URLs; GET-only, vendor-notify (a2 R11)"),
    ("aitheftdetection1n.modisoft.com","anon-leak","anon-leak","same admin API exposure on the 1n tenant (a2 R11); GET-only, vendor-notify"),
    ("ai-td-frontend.modisoft.com",   "anon-leak","frontend",   "AI theft detection frontend host (CT); triage if targeted"),
    ("ai-theft-detection-prod.modisoft.com","anon-leak","api-prod-verify","CT only; NOT in wave8 doc — verify before treating as prod exposure"),

    // ── analytics (module A io-df read surface) ───────────────────────────
    ("io-df-api-prod.modisoft.com",  "analytics","public-api", "keyless (client_code,store_id) sales-forecast read API — tallow.modisoft module A target"),
    ("io-df-api-dev.modisoft.com",   "analytics","public-api-dev", "io-df dev tier (as above)"),
    ("iodfapi1n.modisoft.com",       "analytics","unverified", "CT only; no characterization found — treat as public-api until triaged"),

    // ── partner ───────────────────────────────────────────────────────────
    ("modisoft.axomo.com",           "partner", "dealer-portal","Axomo dealer/partner POS app-store portal; CF 403 interstitial; dealer logins, NOT store-owner accounts (a2 §1.8)"),

    // ── ct-dead: dead CT slots (skip in future dives; role filter) ────────
    ("back.modisoft.com",            "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("back1.modisoft.com",           "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("back2.modisoft.com",           "ct-dead", "dead",       "IIS 404 dead slot (wave8 triage)"),
    ("back3.modisoft.com",           "ct-dead", "dead",       "IIS 404 dead slot (wave8 triage)"),
    ("back4.modisoft.com",           "ct-dead", "dead",       "CT-historical; absent from wave8 pulls — presumed dead"),
    ("back5.modisoft.com",           "ct-dead", "dead",       "IIS 404 dead slot (wave8 triage)"),
    ("back7.modisoft.com",           "ct-dead", "dead",       "IIS 404 dead slot (wave8 triage)"),
    ("back8.modisoft.com",           "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("back9.modisoft.com",           "ct-dead", "misclassified","NOT a Modisoft portal: exposed internal Redgate SQL Monitor (302 /Account/LogIn with role combobox, reset -> red-gate.com). Vendor-exposure flag (a2 §1.8)"),
    ("app.modisoft.com",             "ct-dead", "dead",       "IIS dead slot; app/app1-3 family (wave8 triage)"),
    ("app1.modisoft.com",            "ct-dead", "dead",       "000/IIS dead slot (wave8 triage)"),
    ("app2.modisoft.com",            "ct-dead", "dead",       "000/IIS dead slot (wave8 triage)"),
    ("app3.modisoft.com",            "ct-dead", "dead",       "000/IIS dead slot (wave8 triage)"),
    ("store.modisoft.com",           "ct-dead", "dead",       "dead slot (wave8 triage)"),
    ("clock.modisoft.com",           "ct-dead", "dead",       "retired *.modisoft.net portal family (pos/echecks/clock), NXDOMAIN (a2 §1.5/§1.8)"),
    ("echecks.modisoft.com",         "ct-dead", "dead",       "retired *.modisoft.net portal family, NXDOMAIN (a2 §1.5/§1.8)"),
    ("365.modisoft.com",             "ct-dead", "dead",       "IIS 404 dead slot (wave8 triage)"),
    ("okta.modisoft.com",            "ct-dead", "dead",       "NOT an Okta IdP — dead name (wave8 triage)"),
    ("signup.modisoft.com",          "ct-dead", "dead",       "CT slot; no live signup page confirmed — do not probe as auth (a2 §1.8)"),
    ("admin11.modisoft.com",         "ct-dead", "dead",       "17 certs observed; still 000 connect-fail (wave8 triage)"),
    ("aj.modisoft.com",              "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("da.modisoft.com",              "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("dh.modisoft.com",              "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("ri.modisoft.com",              "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("site1.modisoft.com",           "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("site3.modisoft.com",           "ct-dead", "dead",       "000 connect-fail (wave8 triage)"),
    ("help1.help2.modisoft.com",     "ct-dead", "dead",       "dangling CT name (zone under help2.modisoft.com) — do not chase (a2 §1.8)"),
    ("crm12.modisoft.com",           "crm",     "dead",       "000 connect-fail CRM-family dead slot (wave8 triage)"),
];

/// `estate_hosts() -> String`
///
/// Curated manifest of the Modisoft estate host families: JSON array of
/// `{host, family, role, note?}` rows. Roles drive deep-dive routing —
/// `dead` / `misclassified` slots are encoded so future dives SKIP them,
/// `anon-leak` rows carry the anonymous admin-exposure warning
/// (GET-only, vendor-notify), and every live surface's role names its
/// function (front-*/api-*/merchant-api/mvc-logon/…). Pure local data; no
/// network.
fn estate_hosts(args: Vec<Value>) -> StdlibResult {
    let _ = args; // signature parity: no arguments
    let rows: Vec<serde_json::Value> = ESTATE_ROWS
        .iter()
        .map(|(host, family, role, note)| {
            let mut obj = serde_json::Map::new();
            obj.insert("host".to_string(), json!(host));
            obj.insert("family".to_string(), json!(family));
            obj.insert("role".to_string(), json!(role));
            if !note.is_empty() {
                obj.insert("note".to_string(), json!(note));
            }
            serde_json::Value::Object(obj)
        })
        .collect();
    let manifest = serde_json::to_string(&rows)
        .unwrap_or_else(|e| format!("[{e}]")); // infallible in practice
    Ok(Value::String(manifest))
}

// =====================================================================
// ct_hosts() — crt.sh subdomain enumeration
// =====================================================================

/// Build the crt.sh JSON query URL for a domain: `q=%25.<domain>`
/// (the `%25` is the URL-encoded literal `%` that crt.sh interprets as the
/// wildcard prefix) + `output=json`. Pure — unit-tested.
fn ct_url(domain: &str) -> String {
    format!(
        "https://crt.sh/?q={}&output=json",
        urlencoding::encode(&format!("%.{domain}"))
    )
}

/// Parse a crt.sh JSON body into unique, lower-cased, sorted hostnames.
///
/// crt.sh rows carry `name_value` which may hold several newline-separated
/// names (one per SAN). Wildcard entries (`*.x`) and empty/whitespace names
/// are dropped — they are not concrete hostnames; the apex itself is not
/// implied by a wildcard in this module. A body that is not a JSON array
/// (crt.sh serves a small HTML nginx error page on flaky pulls) is a
/// `modisoft_recon:shape:` error, never a silently-empty result.
fn ct_parse(body: &str) -> Result<Vec<String>, String> {
    let v: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| shape_err(&format!("ct_hosts: body is not JSON: {e}")))?;
    let arr = v
        .as_array()
        .ok_or_else(|| shape_err("ct_hosts: expected a JSON array of certificate rows"))?;
    let mut seen: HashSet<String> = HashSet::new();
    for row in arr {
        let Some(nv) = row.get("name_value").and_then(|x| x.as_str()) else {
            continue;
        };
        for line in nv.split('\n') {
            let h = line.trim().trim_end_matches('.').to_ascii_lowercase();
            if h.is_empty() || h.contains('*') || h.contains(' ') || !h.contains('.') {
                continue;
            }
            seen.insert(h);
        }
    }
    let mut out: Vec<String> = seen.into_iter().collect();
    out.sort();
    Ok(out)
}

/// `ct_hosts(domain: String) -> String`
///
/// GET `https://crt.sh/?q=%25.<domain>&output=json` (governed, retried) and
/// return the deduped, lower-cased, sorted JSON array of unique hostnames
/// found in certificate name_value entries. Wildcard (`*.`) entries and
/// empty names are dropped. Errors: `modisoft_recon:param:` (bad domain),
/// `:http:<status>`, `:net:`, `:shape:`.
fn ct_hosts(args: Vec<Value>) -> StdlibResult {
    let domain = arg_string(&args, 0, "domain")?;
    let domain = domain.trim().to_ascii_lowercase();
    validate_domain(&domain)?;
    let url = ct_url(&domain);
    let body = gov_json_get(&url)?;
    let hosts = ct_parse(&body)?;
    Ok(Value::String(
        serde_json::to_string(&hosts).unwrap_or_else(|_| "[]".to_string()),
    ))
}

// =====================================================================
// probe() — single-URL HTTP fingerprint
// =====================================================================

/// Build the probe JSON from one captured response. Pure — unit-tested
/// through the fixture seam.
fn probe_json(url: &str, resp: &ReconResp) -> serde_json::Value {
    let ct = resp.header("content-type").unwrap_or("").to_string();
    let server = resp.header("server").unwrap_or("").to_string();
    let title = title_from_html(&resp.body);
    json!({
        "url": url,
        "status": resp.status,
        "content_type": ct,
        "server_header": server,
        "title": title,
        "len": resp.len,
        "body_head": head_stripped(&resp.body, PROBE_HEAD_CHARS),
        "final_url": resp.final_url,
    })
}

/// `probe(url: String, path: String?) -> String`
///
/// Fingerprint ONE url (optionally with a path appended): a single
/// redirect-following governed GET with a browser UA. Returns JSON
/// `{url, status, content_type, server_header, title, len, body_head,
/// final_url}` — `title` is the `<title>` text (null when absent),
/// `body_head` is the first 300 chars with control chars stripped, and
/// `final_url` reflects any redirects followed. HTTP statuses (404/405/429/
/// 502/…) are returned in-band — never an error. A transport-level failure
/// (DNS/connect/TLS) returns `{url, status: "ERR", error}`.
fn probe(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?;
    let url = url.trim().to_string();
    validate_http_url(&url)?;
    let path = arg_string_opt(&args, 1, "path")?;
    let full = match path {
        Some(p) => {
            validate_path(&p)?;
            join_base_path(&url, &p)
        }
        None => url.clone(),
    };
    let headers = fp_headers();
    match fp_get(&full, &headers, true) {
        Ok(resp) => Ok(Value::String(probe_json(&full, &resp).to_string())),
        Err(e) => Ok(Value::String(
            json!({"url": full, "status": "ERR", "error": e}).to_string(),
        )),
    }
}

// =====================================================================
// routes() — batch GET route oracle
// =====================================================================

/// One route entry's `title_or_hint`: for 3xx with a Location header the
/// Location IS the finding (`302 -> /account/logon` login gates, logged-out
/// cartzie `302 -> /`), so it wins; otherwise the `<title>` if the body has
/// one (e.g. IIS dead-slot 404 "the resource cannot be found."); otherwise
/// the first [`ROUTE_HINT_CHARS`] chars of the body with controls stripped.
fn route_hint(resp: &ReconResp) -> String {
    if (300..400).contains(&resp.status) {
        if let Some(loc) = resp.header("location") {
            return head_stripped(&format!("Location: {loc}"), ROUTE_HINT_CHARS);
        }
    }
    if let Some(t) = title_from_html(&resp.body) {
        return t;
    }
    head_stripped(&resp.body, ROUTE_HINT_CHARS)
}

/// Batch route oracle core. `pace=false` skips the 400 ms inter-path sleep
/// (used by tests via the fetch seam). `fetch` is the per-path transport;
/// production passes [`fp_get`] with redirects disabled.
fn routes_impl<F>(url: &str, paths: &[String], pace: bool, fetch: F) -> Result<String, String>
where
    F: Fn(&str) -> Result<ReconResp, String>,
{
    let mut out: Vec<serde_json::Value> = Vec::with_capacity(paths.len());
    let mut last_start: Option<Instant> = None;
    for p in paths {
        validate_path(p)?;
        if pace {
            if let Some(t0) = last_start {
                let elapsed = t0.elapsed().as_millis();
                if elapsed < ROUTE_MIN_GAP_MS {
                    std::thread::sleep(Duration::from_millis(
                        (ROUTE_MIN_GAP_MS - elapsed) as u64,
                    ));
                }
            }
        }
        let joined = join_base_path(url, p);
        match fetch(&joined) {
            Ok(resp) => {
                let ct = resp.header("content-type").unwrap_or("").to_string();
                out.push(json!({
                    "path": p,
                    "status": resp.status,
                    "ct": ct,
                    "title_or_hint": route_hint(&resp),
                }));
            }
            Err(e) => {
                out.push(json!({
                    "path": p,
                    "status": "ERR",
                    "error": e,
                }));
            }
        }
        last_start = Some(Instant::now());
    }
    serde_json::to_string(&out).map_err(|e| shape_err(&format!("routes: serialize: {e}")))
}

/// `routes(url: String, paths: [String]) -> String`
///
/// Batch GET route oracle — the a2 discriminator technique. For each path a
/// governed GET (redirects disabled so 3xx stays visible) against
/// `url + path`; returns a JSON array of `{path, status, ct,
/// title_or_hint}` rows. Reading the oracle:
///
///   - `405`            → POST-only route exists (login published)
///   - `404`            → no route (or AFD/istio dead end)
///   - `200` login HTML → SPA catch-all (Next.js /account/login behaviour)
///   - `3xx`            → redirect gate; `title_or_hint` carries the
///                        `Location:` header (`302 -> /account/logon`, …)
///   - IIS dead slot    → 404 title "the resource cannot be found."
///
/// Max 25 paths per call (more is a `modisoft_recon:param:` error — never
/// silently truncated). Missing/Nil/empty `paths` falls back to the
/// [`AUTH_DEFAULT_PATHS`] standard probe set. Paths are paced ≥ 400 ms apart
/// AND through the governor. Per-path transport failures become
/// `{path, status: "ERR", error}` rows; the batch continues.
fn routes(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?;
    let url = url.trim().to_string();
    validate_http_url(&url)?;
    let paths = arg_paths_opt(&args, 1, "paths")?;
    let paths: Vec<String> = match paths {
        Some(list) => list,
        None => AUTH_DEFAULT_PATHS.iter().map(|s| s.to_string()).collect(),
    };
    if paths.len() > ROUTE_MAX_PATHS {
        return Err(param_err(&format!(
            "paths: {len} paths exceed the {ROUTE_MAX_PATHS}-path batch cap",
            len = paths.len()
        )));
    }
    let nofollow = |u: &str| fp_get(u, &fp_headers(), false);
    let out = routes_impl(&url, &paths, true, nofollow)?;
    Ok(Value::String(out))
}

// =====================================================================
// flight() — Next.js RSC flight probe
// =====================================================================

/// `flight(url: String) -> String`
///
/// Next.js RSC probe: a redirect-following governed GET with headers
/// `RSC: 1` + `Accept: text/x-component` and a browser UA. Next.js App
/// Router responses to that header pair are the serialized RSC *flight*
/// payload (server components + server-rendered props — e.g. the
/// per-tenant `apiBaseUrl` baked into the public login page). Returns JSON
/// `{status, len, body}` where `len` is the FULL body byte length and
/// `body` is truncated to 20000 chars. Non-Next.js origins answer with
/// their normal HTML — the probe is harmless either way (it is still a
/// plain GET). Transport failures return `{status: "ERR", error}`.
fn flight(args: Vec<Value>) -> StdlibResult {
    let url = arg_string(&args, 0, "url")?;
    let url = url.trim().to_string();
    validate_http_url(&url)?;
    let headers: Vec<(String, String)> = vec![
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), "text/x-component".to_string()),
        ("RSC".to_string(), "1".to_string()),
    ];
    match fp_get(&url, &headers, true) {
        Ok(resp) => {
            let body = resp.body.chars().take(FLIGHT_MAX_BODY_CHARS).collect::<String>();
            Ok(Value::String(
                json!({"status": resp.status, "len": resp.len, "body": body}).to_string(),
            ))
        }
        Err(e) => Ok(Value::String(
            json!({"status": "ERR", "error": e}).to_string(),
        )),
    }
}

// =====================================================================
// wayback_cdx() — Wayback CDX row dump
// =====================================================================

/// Build the CDX query URL: `url=<domain>*` (prefix wildcard), `output=json`,
/// `limit=N`. `limit` is already clamped by the caller. Pure — unit-tested.
fn wb_url(domain: &str, limit: i128) -> String {
    format!(
        "https://web.archive.org/cdx/search/cdx?url={}*&output=json&limit={}",
        urlencoding::encode(domain),
        limit
    )
}

/// Parse a Wayback CDX JSON body into row objects. CDX `output=json` returns
/// `[[header, …], [row, …], …]` — the FIRST row is the header row and is
/// skipped. Each data row is mapped onto the five fields this module
/// exposes: `urlkey, timestamp, original, statuscode, mimetype`. Rows are
/// mapped by header name when the header row is present (robust against
/// column reordering) and positionally otherwise. Pure — unit-tested.
fn wb_parse(body: &str) -> Result<Vec<serde_json::Value>, String> {
    let v: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| shape_err(&format!("wayback_cdx: body is not JSON: {e}")))?;
    let arr = v
        .as_array()
        .ok_or_else(|| shape_err("wayback_cdx: expected a JSON array of rows"))?;
    let mut out: Vec<serde_json::Value> = Vec::new();
    // Column names captured ONCE from the first (header) row of CDX
    // `output=json` — rows are then mapped by name so a column reorder on
    // Wayback's side cannot silently shift our fields.
    let mut header: Option<Vec<String>> = None;
    for (i, row) in arr.iter().enumerate() {
        let Some(cells) = row.as_array() else {
            return Err(shape_err(&format!(
                "wayback_cdx: row {i} is not a JSON array"
            )));
        };
        if header.is_none() {
            // Row 0 is the header row (["urlkey","timestamp","original",…]).
            let names: Vec<String> = cells
                .iter()
                .map(|c| c.as_str().unwrap_or("").to_string())
                .collect();
            if names.len() >= 5 && names.iter().all(|n| !n.is_empty()) {
                header = Some(names);
                continue; // skip the header row
            }
            // Malformed/missing header: fall through and map positionally.
        }
        let col_idx = |key: &str| -> Option<usize> {
            match &header {
                Some(h) => h.iter().position(|k| k == key),
                None => ["urlkey", "timestamp", "original", "statuscode", "mimetype"]
                    .iter()
                    .position(|k| *k == key),
            }
        };
        let mut obj = serde_json::Map::new();
        for key in ["urlkey", "timestamp", "original", "statuscode", "mimetype"] {
            if let Some(idx) = col_idx(key) {
                if let Some(c) = cells.get(idx) {
                    obj.insert(key.to_string(), c.clone());
                }
            }
        }
        out.push(serde_json::Value::Object(obj));
    }
    Ok(out)
}

/// `wayback_cdx(domain: String, limit: Int?) -> String`
///
/// GET `https://web.archive.org/cdx/search/cdx?url=<domain>*&output=json&
/// limit=N` (governed, retried). `limit` defaults to 200 and clamps into
/// 1..=5000. Returns a JSON array of `{urlkey, timestamp, original,
/// statuscode, mimetype}` rows — one per captured snapshot — with the CDX
/// header row skipped. Errors: `modisoft_recon:param:` / `:http:` / `:net:`
/// / `:shape:`.
fn wayback_cdx(args: Vec<Value>) -> StdlibResult {
    let domain = arg_string(&args, 0, "domain")?;
    let domain = domain.trim().to_ascii_lowercase();
    validate_domain(&domain)?;
    let limit = match arg_int_opt(&args, 1, "limit")? {
        Some(n) => clamp(n, 1, WAYBACK_MAX_LIMIT),
        None => WAYBACK_DEFAULT_LIMIT,
    };
    let url = wb_url(&domain, limit);
    let body = gov_json_get(&url)?;
    let rows = wb_parse(&body)?;
    Ok(Value::String(
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string()),
    ))
}

// =====================================================================
// Tests (offline — inline fixtures through the transport seam; no network)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Serializes the tests that install/remove `FETCH_OVERRIDE` — the seam
    /// is process-global and cargo runs tests concurrently, so seam tests
    /// take this guard for the whole install → run → clear window.
    static SEAM_LOCK: Mutex<()> = Mutex::new(());

    // ── Fixture transport (URL-keyed, deterministic, no network) ─────────

    const FIXTURE_LOGIN_HTML: &str = "<!doctype html><html><head>\
<title>Sign in to your account</title></head><body>\
<form action=\"/account/login\"><input name=\"UserName\">\
<input name=\"Password\" type=\"password\"></form></body></html>";

    /// Minimal OpenAPI document served to the `openapi_surface` test.
    const FIXTURE_SPEC_JSON: &str = r#"{"openapi":"3.0.1","info":{"title":"Fixture API","version":"v1"},"components":{"securitySchemes":{"ApiKey":{"type":"apiKey","in":"header","name":"X-K"}}},"paths":{"/a":{"get":{"summary":"read it"}},"/b":{"post":{"summary":"write it","requestBody":{"content":{"multipart/form-data":{}}}}}}}"#;

    /// Test transport served through `FETCH_OVERRIDE`. Behaviour is keyed on
    /// the URL, so parallel tests cannot interfere with each other (they all
    /// install the same deterministic function).
    fn fixture_fetch(url: &str, _headers: &[(String, String)]) -> Result<ReconResp, String> {
        if url.contains("errhost") {
            return Err("dns resolution failed (fixture)".to_string());
        }
        let (status, body, ct, server, location): (u16, String, &str, &str, &str) =
            if url.contains("405only") {
                (405, String::new(), "text/plain", "nginx", "")
            } else if url.contains("spec.json") {
                (
                    200,
                    FIXTURE_SPEC_JSON.to_string(),
                    "application/json",
                    "istio-envoy",
                    "",
                )
            } else if url.contains("redirectme") {
                (
                    302,
                    String::new(),
                    "text/html",
                    "Microsoft-IIS/10.0",
                    "/account/logon?returnUrl=%2F",
                )
            } else if url.contains("logon") {
                (200, FIXTURE_LOGIN_HTML.to_string(), "text/html", "Microsoft-IIS/10.0", "")
            } else if url.contains("noredir") {
                (200, "redirect target body".to_string(), "text/html", "server", "")
            } else {
                (
                    200,
                    "<title>Fixtured Home</title><p>hello</p>".to_string(),
                    "text/html; charset=utf-8",
                    "cloudflare",
                    "",
                )
            };
        let mut headers = vec![
            ("content-type".to_string(), ct.to_string()),
            ("server".to_string(), server.to_string()),
        ];
        if !location.is_empty() {
            headers.push(("location".to_string(), location.to_string()));
        }
        let len = body.len();
        Ok(ReconResp {
            status,
            body,
            len,
            headers,
            final_url: url.to_string(),
        })
    }

    fn install_fixture_transport() {
        *FETCH_OVERRIDE.lock().unwrap() = Some(fixture_fetch);
    }

    fn clear_fixture_transport() {
        *FETCH_OVERRIDE.lock().unwrap() = None;
    }

    // ── estate_hosts ─────────────────────────────────────────────────────

    #[test]
    fn estate_manifest_is_valid_json_with_expected_shape() {
        let out = estate_hosts(vec![]).expect("estate_hosts() cannot fail");
        let Value::String(s) = out else {
            panic!("expected String result");
        };
        let v: serde_json::Value =
            serde_json::from_str(&s).expect("estate manifest must be valid JSON");
        let rows = v.as_array().expect("manifest must be an array");
        assert!(rows.len() >= 60, "manifest too thin: {}", rows.len());
        let mut hosts = HashSet::new();
        for row in rows {
            assert!(row.get("host").and_then(|h| h.as_str()).is_some(), "host key required");
            assert!(row.get("family").and_then(|f| f.as_str()).is_some(), "family key required");
            assert!(row.get("role").and_then(|r| r.as_str()).is_some(), "role key required");
            let h = row["host"].as_str().unwrap();
            assert!(hosts.insert(h.to_string()), "duplicate host {h}");
        }
    }

    #[test]
    fn estate_manifest_carries_key_roles_and_families() {
        let Value::String(s) = estate_hosts(vec![]).unwrap() else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let rows = v.as_array().unwrap();
        let by_host = |h: &str| rows.iter().find(|r| r["host"] == json!(h));
        let by_role = |role: &str| rows.iter().filter(|r| r["role"] == json!(role)).count();
        // The a2 discriminator surfaces must be present with the right roles.
        assert_eq!(by_host("insightsn.modisoft.com").unwrap()["role"], json!("front-prod"));
        assert_eq!(by_host("insightsbackn.modisoft.com").unwrap()["role"], json!("api-prod"));
        assert_eq!(by_host("back6.modisoft.com").unwrap()["role"], json!("merchant-api"));
        assert_eq!(by_host("back9.modisoft.com").unwrap()["role"], json!("misclassified"));
        assert_eq!(by_host("cartzie.com").unwrap()["role"], json!("web"));
        assert_eq!(by_host("tq.modisoft.com").unwrap()["role"], json!("tallyquick-web"));
        assert_eq!(by_host("modisoft.axomo.com").unwrap()["role"], json!("dealer-portal"));
        assert_eq!(by_host("observ.modisoft.com").unwrap()["role"], json!("collector"));
        // anon-leak marked on the admin-exposure hosts (vendor-notify).
        assert_eq!(
            by_host("ai-theft-detection-dev.modisoft.com").unwrap()["role"],
            json!("anon-leak")
        );
        assert!(by_host("ai-theft-detection-dev.modisoft.com").unwrap()["note"]
            .as_str()
            .unwrap()
            .contains("vendor-notify"));
        // Dead slots outnumber live ones; all wave-8 dead names present.
        assert!(by_role("dead") > 20, "dead slots: {}", by_role("dead"));
        for dead in [
            "back1.modisoft.com",
            "clock.modisoft.com",
            "echecks.modisoft.com",
            "365.modisoft.com",
            "okta.modisoft.com",
            "signup.modisoft.com",
        ] {
            assert_eq!(by_host(dead).expect(dead)["role"], json!("dead"));
        }
        // back9 misclassification note names the actual product (Redgate).
        let b9 = by_host("back9.modisoft.com").unwrap();
        assert!(b9["note"].as_str().unwrap().contains("Redgate"));
    }

    // ── ct_hosts URL construction + parse ────────────────────────────────

    #[test]
    fn ct_url_encodes_wildcard_percent() {
        assert_eq!(
            ct_url("modisoft.com"),
            "https://crt.sh/?q=%25.modisoft.com&output=json"
        );
    }

    #[test]
    fn ct_parse_dedupes_sorts_and_drops_wildcards() {
        let fixture = r#"[
            {"name_value": "WWW.Modisoft.com\n*.modisoft.com\nMODISOFT.COM"},
            {"name_value": "insightsn.modisoft.com\ninsightsn.modisoft.com"},
            {"name_value": ""},
            {"name_value": "shop.modisoft.com\n*.shop.modisoft.com"},
            {"name_value": "back6.modisoft.com"}
        ]"#;
        let hosts = ct_parse(fixture).expect("fixture must parse");
        assert_eq!(
            hosts,
            vec![
                "back6.modisoft.com",
                "insightsn.modisoft.com",
                "modisoft.com",
                "shop.modisoft.com",
                "www.modisoft.com",
            ]
        );
        assert!(
            hosts.iter().all(|h| !h.contains('*')),
            "wildcards must be dropped"
        );
    }

    #[test]
    fn ct_parse_rejects_non_array_body_as_shape_error() {
        let err = ct_parse("<html>502 Bad Gateway</html>").expect_err("HTML is not CT JSON");
        assert!(err.starts_with("modisoft_recon:shape:"), "prefix wrong: {err}");
    }

    #[test]
    fn ct_parse_empty_body_is_empty_list() {
        assert_eq!(ct_parse("[]").expect("empty array parses"), Vec::<String>::new());
    }

    #[test]
    fn domain_validation_rejects_schemes_and_paths() {
        assert!(validate_domain("modisoft.com").is_ok());
        assert!(validate_domain("a-b.c_d.modisoft.com").is_ok());
        assert!(validate_domain("").is_err());
        assert!(validate_domain("modisoft").is_err());
        assert!(validate_domain("https://modisoft.com").is_err());
        assert!(validate_domain("modisoft.com/path").is_err());
        assert!(validate_domain("modisoft.com:443").is_err());
        assert!(validate_domain("modisoft.com?a=1").is_err());
    }

    #[test]
    fn bad_ct_domain_is_param_error_before_any_network() {
        let err = ct_hosts(vec![Value::String("http://x.com".into())]).expect_err("must fail");
        assert!(err.starts_with("modisoft_recon:param:"), "prefix wrong: {err}");
    }

    // ── probe: fingerprint shape, title regex, ERR mapping ───────────────

    #[test]
    fn probe_title_extraction() {
        assert_eq!(
            title_from_html("<html><head><title>Hello World</title></head></html>"),
            Some("Hello World".to_string())
        );
        // Case-insensitive tag, attributes, multiline body (control chars —
        // including newlines — are stripped, so the title comes out on one
        // line, JSON/log-safe).
        assert_eq!(
            title_from_html("<TITLE data-x=\"1\">\n  Sign in\n to your account\n</TITLE>"),
            Some("Sign in to your account".to_string())
        );
        // No title at all.
        assert_eq!(title_from_html("<html><body>nothing</body></html>"), None);
        // Unterminated title is tolerated up to end of input.
        assert_eq!(title_from_html("<title>dangling"), Some("dangling".to_string()));
        // Control chars are stripped from titles.
        assert_eq!(title_from_html("<title>a\u{1}\u{2}b</title>"), Some("ab".to_string()));
    }

    #[test]
    fn probe_fingerprint_shape_via_fixture_transport() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let out = probe(vec![Value::String("https://www.modisoft.com".into())])
            .expect("probe returns JSON even on fixture");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).expect("probe output is JSON");
        assert_eq!(v["status"], json!(200));
        assert_eq!(v["url"], json!("https://www.modisoft.com"));
        assert_eq!(v["content_type"], json!("text/html; charset=utf-8"));
        assert_eq!(v["server_header"], json!("cloudflare"));
        assert_eq!(v["title"], json!("Fixtured Home"));
        assert_eq!(v["len"], json!(40));
        assert!(v["body_head"].as_str().unwrap().contains("<title>"));
        assert_eq!(v["final_url"], json!("https://www.modisoft.com"));
        clear_fixture_transport();
    }

    #[test]
    fn probe_with_path_joins_base() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let out = probe(vec![
            Value::String("https://insights.modisoft.com".into()),
            Value::String("/account/logon".into()),
        ])
        .expect("ok");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["title"], json!("Sign in to your account"));
        // Joined URL used for the request; fixture served login HTML on logon.
        assert_eq!(v["server_header"], json!("Microsoft-IIS/10.0"));
        clear_fixture_transport();
    }

    #[test]
    fn probe_transport_error_returns_err_status_json() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let out = probe(vec![Value::String("https://errhost.invalid".into())])
            .expect("probe must not Err on transport failure");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["status"], json!("ERR"));
        assert!(v["error"].as_str().unwrap().contains("dns resolution failed"));
        clear_fixture_transport();
    }

    #[test]
    fn probe_rejects_bad_urls_as_param_errors() {
        let err = probe(vec![Value::String("ftp://x".into())]).expect_err("non-http rejected");
        assert!(err.starts_with("modisoft_recon:param:"));
        let err = probe(vec![Value::Int(7)]).expect_err("Int url rejected");
        assert!(err.starts_with("modisoft_recon:param:"));
    }

    // ── routes: batch oracle, cap, default paths, redirect hint ──────────

    #[test]
    fn routes_caps_at_25_paths_with_param_error() {
        // Cap check fires before any transport — safe without a seam.
        let too_many: Vec<Value> = (0..26)
            .map(|i| Value::String(format!("/p{i}")))
            .collect();
        let err = routes(vec![
            Value::String("https://example.com".into()),
            Value::Array(too_many),
        ])
        .expect_err("26 paths must be rejected");
        assert!(err.starts_with("modisoft_recon:param:"), "prefix wrong: {err}");
        assert!(err.contains("25"), "cap detail missing: {err}");
    }

    #[test]
    fn routes_maps_statuses_and_hints_via_fixture_transport() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let paths: Vec<Value> = vec![
            Value::String("/405only/api/login".into()),
            Value::String("/account/logon".into()),
            Value::String("/redirectme".into()),
        ];
        let out = routes(vec![
            Value::String("https://insightsbackn.modisoft.com".into()),
            Value::Array(paths),
        ])
        .expect("routes returns rows");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let rows = v.as_array().unwrap();
        assert_eq!(rows.len(), 3);
        // 405 = POST-only route exists (login published) — the a2 signal.
        assert_eq!(rows[0]["status"], json!(405));
        assert_eq!(rows[0]["path"], json!("/405only/api/login"));
        // 200 login HTML = SPA catch-all / MVC logon page; title as hint.
        assert_eq!(rows[1]["status"], json!(200));
        assert_eq!(rows[1]["title_or_hint"], json!("Sign in to your account"));
        // 302 carries the Location as title_or_hint — redirect gate.
        assert_eq!(rows[2]["status"], json!(302));
        assert!(
            rows[2]["title_or_hint"]
                .as_str()
                .unwrap()
                .starts_with("Location: /account/logon"),
            "302 hint must carry Location"
        );
        assert!(rows[2]["ct"].as_str().unwrap().contains("html"));
        clear_fixture_transport();
    }

    #[test]
    fn routes_defaults_to_auth_default_paths() {
        // routes(url) with no paths argument → the 9 standard probes.
        let defaults = AUTH_DEFAULT_PATHS;
        assert_eq!(defaults.len(), 9);
        assert!(defaults.contains(&"/swagger/v1/swagger.json"));
        assert!(defaults.contains(&"/account/logon"));
        assert!(defaults.contains(&"/Account/LogIn"));
        // And the empty-array form behaves identically (pure decision).
        let resolved: Vec<String> = match arg_paths_opt(&[], 1, "paths").unwrap() {
            None => defaults.iter().map(|s| s.to_string()).collect(),
            Some(_) => unreachable!(),
        };
        assert_eq!(resolved.len(), 9);
    }

    #[test]
    fn routes_path_validation_rejects_absolute_and_weird_paths() {
        assert!(validate_path("/account/login").is_ok());
        assert!(validate_path("account/login").is_ok());
        assert!(validate_path("/swagger?x=1").is_ok());
        assert!(validate_path("").is_err());
        assert!(validate_path("//evil.com/x").is_err());
        assert!(validate_path("https://evil.com/x").is_err());
        assert!(validate_path("/x#frag").is_err());
        assert!(validate_path("/x y").is_err());
        let err = routes(vec![
            Value::String("https://example.com".into()),
            Value::Array(vec![Value::String("//evil.com".into())]),
        ])
        .expect_err("protocol-relative path rejected");
        assert!(err.starts_with("modisoft_recon:param:"));
    }

    #[test]
    fn routes_batch_transport_error_produces_err_row_and_continues() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let paths: Vec<Value> = vec![
            Value::String("/errhost/x".into()),
            Value::String("/ok".into()),
        ];
        let out = routes(vec![
            Value::String("https://example.com".into()),
            Value::Array(paths),
        ])
        .expect("batch continues past per-path errors");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let rows = v.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["status"], json!("ERR"));
        assert!(rows[0]["error"].as_str().unwrap().contains("dns"));
        assert_eq!(rows[1]["status"], json!(200));
        clear_fixture_transport();
    }

    #[test]
    fn routes_impl_pacing_skipped_when_pace_disabled() {
        // pace=false must not sleep (unit-test speed). Just prove the pure
        // gap math the pacing uses: immediate second call < 400ms → sleeps.
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let t0 = Instant::now();
        let out = routes_impl(
            "https://example.com",
            &["/a".to_string(), "/b".to_string()],
            false,
            |u| fp_get(u, &fp_headers(), false),
        )
        .expect("ok");
        assert!(t0.elapsed().as_millis() < 300, "fixture run must not pace");
        assert!(out.contains("\"status\":200"));
        clear_fixture_transport();
    }

    // ── flight ───────────────────────────────────────────────────────────

    #[test]
    fn flight_truncates_body_to_20000_chars_and_reports_full_len() {
        let _guard = SEAM_LOCK.lock().unwrap();
        // A fn item (no captures) is required to install into the seam.
        *FETCH_OVERRIDE.lock().unwrap() = Some(long_body_fetch);
        let out = flight(vec![Value::String("https://flighthost/x".into())]).expect("ok");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["status"], json!(200));
        assert_eq!(v["len"], json!(20_050), "len reports the FULL body");
        assert_eq!(v["body"].as_str().unwrap().chars().count(), 20_000);
        clear_fixture_transport();
    }

    /// 20 050-char body served for `flighthost` URLs (RSC payload over the
    /// truncation ceiling); every other URL falls through to the standard
    /// fixture transport.
    static LONG_BODY: LazyLock<String> = LazyLock::new(|| "x".repeat(20_050));

    fn long_body_fetch(url: &str, h: &[(String, String)]) -> Result<ReconResp, String> {
        if url.contains("flighthost") {
            let body = LONG_BODY.as_str();
            Ok(ReconResp {
                status: 200,
                body: body.to_string(),
                len: body.len(),
                headers: vec![("content-type".to_string(), "text/x-component".into())],
                final_url: url.to_string(),
            })
        } else {
            fixture_fetch(url, h)
        }
    }

    #[test]
    fn flight_transport_error_returns_err_status() {
        let _guard = SEAM_LOCK.lock().unwrap();
        install_fixture_transport();
        let out = flight(vec![Value::String("https://errhost.invalid".into())]).expect("ok");
        let Value::String(s) = out else { panic!() };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["status"], json!("ERR"));
        assert!(v["error"].as_str().unwrap().contains("dns"));
        clear_fixture_transport();
    }

    // ── wayback_cdx URL + parse ──────────────────────────────────────────

    #[test]
    fn wb_url_builds_cdx_query_with_limit() {
        assert_eq!(
            wb_url("modisoft.com", 200),
            "https://web.archive.org/cdx/search/cdx?url=modisoft.com*&output=json&limit=200"
        );
        assert_eq!(
            wb_url("a_b.c", 5),
            "https://web.archive.org/cdx/search/cdx?url=a_b.c*&output=json&limit=5"
        );
    }

    #[test]
    fn wb_limit_clamps_into_range() {
        assert_eq!(clamp(-5, 1, WAYBACK_MAX_LIMIT), 1);
        assert_eq!(clamp(999_999, 1, WAYBACK_MAX_LIMIT), 5_000);
        assert_eq!(clamp(150, 1, WAYBACK_MAX_LIMIT), 150);
    }

    #[test]
    fn wb_parse_skips_header_row_and_maps_columns() {
        let fixture = r#"[
            ["urlkey","timestamp","original","statuscode","mimetype","digest","length"],
            ["com,modisoft)/","20240101000000","https://modisoft.com/","200","text/html","ABC123","12345"],
            ["com,modisoft)/insights","20240102000000","https://modisoft.com/insights","301","text/html","DEF456","678"]
        ]"#;
        let rows = wb_parse(fixture).expect("fixture parses");
        assert_eq!(rows.len(), 2, "header row must be skipped");
        assert_eq!(rows[0]["original"], json!("https://modisoft.com/"));
        assert_eq!(rows[0]["statuscode"], json!("200"));
        assert_eq!(rows[0]["timestamp"], json!("20240101000000"));
        assert_eq!(rows[0]["urlkey"], json!("com,modisoft)/"));
        assert_eq!(rows[0]["mimetype"], json!("text/html"));
        assert_eq!(rows[1]["statuscode"], json!("301"));
        // digest/length are NOT part of the module contract — dropped.
        assert!(rows[0].get("digest").is_none());
    }

    #[test]
    fn wb_parse_handles_empty_and_short_rows() {
        assert_eq!(wb_parse("[]").expect("empty parses").len(), 0);
        // Row shorter than the header → only mapped cells present.
        let fixture = r#"[
            ["urlkey","timestamp","original","statuscode","mimetype"],
            ["com,x)/","20240101000000","https://x.com/"]
        ]"#;
        let rows = wb_parse(fixture).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["original"], json!("https://x.com/"));
        assert!(rows[0].get("statuscode").is_none());
    }

    #[test]
    fn wb_parse_rejects_non_json_as_shape_error() {
        let err = wb_parse("rate limited, try later").expect_err("must fail");
        assert!(err.starts_with("modisoft_recon:shape:"));
    }

    #[test]
    fn bad_wayback_domain_is_param_error() {
        let err = wayback_cdx(vec![Value::String("https://x.com".into())]).expect_err("must fail");
        assert!(err.starts_with("modisoft_recon:param:"));
    }

    // ── dispatch + error-prefix contract ─────────────────────────────────

    #[test]
    fn dispatch_known_and_unknown_functions() {
        for f in [
            "estate_hosts",
            "ct_hosts",
            "probe",
            "routes",
            "flight",
            "wayback_cdx",
            "redact_artifact",
            "sas_parse",
            "cert_siblings",
            "spec_drift",
            "route_delta",
            "header_policy",
        ] {
            assert!(is_known_function(f), "{f} must be known");
            assert!(dispatch(f, vec![]).is_some(), "{f} must dispatch");
        }
        assert!(!is_known_function("nope"));
        assert!(dispatch("nope", vec![]).is_none());
        assert!(dispatch_method(&Value::Nil, "x", vec![]).is_none());
    }

    #[test]
    fn error_prefixes_match_documented_contract() {
        assert!(http_err(404, "https://x").starts_with("modisoft_recon:http:404:"));
        assert!(net_err("dns failed").starts_with("modisoft_recon:net:"));
        assert!(shape_err("bad body").starts_with("modisoft_recon:shape:"));
        assert!(param_err("bad arg").starts_with("modisoft_recon:param:"));
    }

    // ── evidence hygiene: redaction, SAS claims, spec/route/header diffs ──

    #[test]
    fn redact_strips_every_credential_class_and_counts_it() {
        let input = concat!(
            "Authorization: Bearer abcdefghijklmnop\n",
            "url=https://x.blob.core.windows.net/c/b?sv=1&sig=QUJDREVGR0hJSktMTU5PUA%3D%3D\n",
            "token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U\n",
            "api_key = sk-live-0123456789abcdef\n",
            "owner: safi@example.com phone 555-123-4567\n",
        );
        let (clean, counts) = redact_text(input);
        for banned in [
            "abcdefghijklmnop",
            "QUJDREVGR0hJSktMTU5PUA",
            "dozjgNryP4J3jVmNHl0w5N",
            "sk-live-0123456789abcdef",
            "safi@example.com",
            "555-123-4567",
        ] {
            assert!(!clean.contains(banned), "leaked {banned}: {clean}");
        }
        let labels: Vec<&str> = counts.iter().map(|(l, _)| *l).collect();
        for wanted in ["sas_signature", "bearer_token", "jwt", "api_key", "email", "phone"] {
            assert!(labels.contains(&wanted), "missing class {wanted} in {labels:?}");
        }
        assert_eq!(clean.matches("[REDACTED]").count() >= 2, true, "{clean}");
    }

    #[test]
    fn redact_leaves_benign_text_untouched() {
        let (clean, counts) = redact_text("HTTP 200 from insightsn.modisoft.com, 6.5 KB");
        assert_eq!(clean, "HTTP 200 from insightsn.modisoft.com, 6.5 KB");
        assert!(counts.is_empty(), "unexpected redactions: {counts:?}");
    }

    #[test]
    fn sas_summary_reports_scope_permissions_and_never_the_signature() {
        let url = "https://modisoftprod.blob.core.windows.net/exports/bundle.zip\
                   ?sv=2022-11-02&ss=b&srt=sco&sr=c&sp=rl&se=2028-05-31T21:00:00Z\
                   &st=2025-05-31T21:00:00Z&spr=https&sig=QUJDREVGR0hJSktMTU5PUA%3D%3D";
        let v = sas_summarise(url);
        assert_eq!(v["status"], json!("OK"));
        assert_eq!(v["service"], json!("blob"));
        assert_eq!(v["account"], json!("modisoftprod"));
        assert_eq!(v["container"], json!("exports"));
        assert_eq!(v["blob"], json!("bundle.zip"));
        assert_eq!(v["container_scope"], json!(true));
        let perms: Vec<&str> = v["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p.as_str())
            .collect();
        assert!(perms.contains(&"read") && perms.contains(&"list"));
        let risk: Vec<&str> = v["risk"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r.as_str())
            .collect();
        assert!(risk.contains(&"container_scope_not_blob"), "{risk:?}");
        assert!(risk.contains(&"enumerate_every_blob_under_scope"), "{risk:?}");
        assert!(v["days_remaining"].as_i64().unwrap() > 365);
        // The credential itself must never appear in the report.
        let rendered = v.to_string();
        assert!(!rendered.contains("QUJDREVGR0hJSktMTU5PUA"), "{rendered}");
        assert_eq!(v["sig_len"], json!(24));
        assert_eq!(v["sig_present"], json!(true));
    }

    #[test]
    fn sas_summary_flags_write_and_delete_and_unsigned_urls() {
        let url =
            "https://a.blob.core.windows.net/c/b?sr=b&sp=rwdlacpo&se=2027-01-01T00:00:00Z&sig=x";
        let v = sas_summarise(url);
        let risk: Vec<&str> = v["risk"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r.as_str())
            .collect();
        for wanted in ["can_write", "can_delete", "can_change_acl"] {
            assert!(risk.contains(&wanted), "missing {wanted} in {risk:?}");
        }
        assert_eq!(v["container_scope"], json!(false));

        let unsigned = sas_summarise("https://a.blob.core.windows.net/c/b");
        assert_eq!(unsigned["status"], json!("NOT_SIGNED"));
    }

    #[test]
    fn spec_diff_reports_only_operation_keys_and_scheme_names() {
        let a: JsonValue = serde_json::from_str(
            r#"{"info":{"version":"1.0"},"paths":{"/orders":{"get":{}},"/items":{"get":{}}},
                "components":{"securitySchemes":{"apiKey":{"type":"apiKey"}}}}"#,
        )
        .unwrap();
        let b: JsonValue = serde_json::from_str(
            r#"{"info":{"version":"1.1"},"paths":{"/orders":{"get":{},"post":{}},"/items":{"get":{}}},
                "components":{"securitySchemes":{"apiKey":{"type":"apiKey"},"oauth":{"type":"oauth2"}}}}"#,
        )
        .unwrap();
        let d = spec_diff(&a, &b);
        assert_eq!(d["operations_a"], json!(2));
        assert_eq!(d["operations_b"], json!(3));
        assert_eq!(d["added"], json!(["POST /orders"]));
        assert_eq!(d["added_count"], json!(1));
        assert_eq!(d["removed_count"], json!(0));
        assert_eq!(d["security_schemes_added"], json!(["oauth"]));
        assert_eq!(d["identical_operation_set"], json!(false));
        assert_eq!(d["api_version_a"], json!("1.0"));
        assert_eq!(d["api_version_b"], json!("1.1"));

        assert_eq!(spec_diff(&a, &a)["identical_operation_set"], json!(true));
    }

    #[test]
    fn route_delta_reports_only_disagreeing_paths() {
        let rows = vec![
            ("/api/status".to_string(), 200u16, "json".to_string(), 200u16, "json".to_string()),
            ("/admin".to_string(), 302u16, "login-gate".to_string(), 200u16, "html".to_string()),
            ("/static/app.js".to_string(), 404u16, "not-found".to_string(), 404u16, "not-found".to_string()),
        ];
        let d = route_delta_rows(&rows);
        assert_eq!(d["paths"], json!(3));
        assert_eq!(d["identical"], json!(2));
        assert_eq!(d["changed"], json!(1));
        assert_eq!(d["changes"][0]["path"], json!("/admin"));
        assert_eq!(d["changes"][0]["status_changed"], json!(true));
        assert_eq!(d["changes"][0]["a"]["status"], json!(302));
        assert_eq!(d["changes"][0]["b"]["hint"], json!("html"));
    }

    #[test]
    fn header_policy_eval_flags_missing_weak_and_cookie_attributes() {
        let headers = vec![
            ("strict-transport-security".to_string(), "max-age=0".to_string()),
            ("content-security-policy".to_string(), "default-src 'self' 'unsafe-inline'".to_string()),
            ("access-control-allow-origin".to_string(), "*".to_string()),
            ("server".to_string(), "Microsoft-IIS/10.0".to_string()),
            (
                "set-cookie".to_string(),
                "session=SUPERSECRET; Path=/; SameSite=Lax".to_string(),
            ),
        ];
        let p = header_policy_eval(200, &headers);
        assert_eq!(p["http_status"], json!(200));
        assert_eq!(p["hsts_max_age"], json!(0));
        let weak: Vec<&str> = p["weak"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|w| w.as_str())
            .collect();
        for wanted in [
            "csp_unsafe_inline",
            "hsts_max_age_zero",
            "cors_wildcard",
            "cookie_without_secure",
            "cookie_without_httponly",
        ] {
            assert!(weak.contains(&wanted), "missing {wanted} in {weak:?}");
        }
        let missing: Vec<&str> = p["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m.as_str())
            .collect();
        assert!(missing.contains(&"x-frame-options"), "{missing:?}");
        assert!(missing.contains(&"referrer-policy"), "{missing:?}");
        assert!(!missing.contains(&"strict-transport-security"), "{missing:?}");
        assert_eq!(p["cookies"][0]["name"], json!("session"));
        assert_eq!(p["cookies"][0]["same_site"], json!("lax"));
        // Cookie values are never reported.
        assert!(!p.to_string().contains("SUPERSECRET"));
    }

    #[test]
    fn join_base_path_normalizes_slashes() {
        assert_eq!(
            join_base_path("https://x.com", "/account/login"),
            "https://x.com/account/login"
        );
        assert_eq!(
            join_base_path("https://x.com/", "account/login"),
            "https://x.com/account/login"
        );
        assert_eq!(
            join_base_path("https://x.com/api", "/v1?q=1"),
            "https://x.com/api/v1?q=1"
        );
    }

    #[test]
    fn head_stripped_removes_controls_and_truncates() {
        assert_eq!(head_stripped("a\u{1}b\u{2}c", 10), "abc");
        assert_eq!(head_stripped("abcdefghij", 3), "abc");
        assert_eq!(head_stripped("", 300), "");
    }

    // ── cryptographic provenance + contract extraction ────────────────────

    #[test]
    fn sha256_hex_matches_known_vector() {
        // NIST FIPS 180-2 "abc" vector — pins the digest, not just its length.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc").len(), 64);
    }

    #[test]
    fn tls_peer_rejects_bad_domain_before_any_network() {
        let err = tls_peer(vec![Value::String("https://x.com".into())]).expect_err("must fail");
        assert!(err.starts_with("modisoft_recon:param:"), "prefix wrong: {err}");
        let err = tls_peer(vec![Value::String("x.com".into()), Value::Int(0)])
            .expect_err("port 0 must fail");
        assert!(err.starts_with("modisoft_recon:param:"), "prefix wrong: {err}");
    }

    #[test]
    fn dns_records_rejects_unknown_type_before_any_network() {
        let err = dns_records(vec![
            Value::String("x.com".into()),
            Value::String("AXFR".into()),
        ])
        .expect_err("AXFR must be refused");
        assert!(err.starts_with("modisoft_recon:param:"), "prefix wrong: {err}");
        assert!(err.contains("AXFR"), "detail missing: {err}");
    }

    #[test]
    fn openapi_surface_classifies_reads_and_writes() {
        // Pure summariser — no transport, so no shared-seam race.
        let doc: serde_json::Value = serde_json::from_str(FIXTURE_SPEC_JSON).unwrap();
        let v = openapi_summarise(&doc, "https://example.com/spec.json", FIXTURE_SPEC_JSON);
        assert_eq!(v["status"], json!("OK"));
        assert_eq!(v["counts"]["operations"], json!(2));
        assert_eq!(v["counts"]["reads"], json!(1));
        assert_eq!(v["counts"]["writes"], json!(1));
        assert_eq!(v["security_schemes"][0]["header"], json!("X-K"));
        assert_eq!(v["sha256"].as_str().unwrap().len(), 64);
        // And the digest must track the body it was handed.
        assert_eq!(v["sha256"], json!(sha256_hex(FIXTURE_SPEC_JSON.as_bytes())));
    }
}
