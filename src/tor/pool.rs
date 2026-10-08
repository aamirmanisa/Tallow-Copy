//! Tor connection pool with circuit rotation policies.
//!
//! [`TorPool`] wraps a [`TorManager`] and provides high-level methods for
//! obtaining fresh Tor circuits, stream-isolated proxy configs, and
//! round-robin instance selection with configurable rotation.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use tallow_net::privacy::socks5::{ProxyAuth, ProxyConfig};
use tallow_net::privacy::tor_control::{AuthMethod, TorControlPort, TorError};

use crate::browser::stealth::StealthProfile;
use crate::browser::tor_stealth::{adjust_stealth_for_tor, tor_browser_profile};

use super::manager::TorManager;

// ---------------------------------------------------------------------------
// RotationPolicy
// ---------------------------------------------------------------------------

/// Determines when the pool requests a new Tor circuit (NEWNYM).
#[derive(Debug, Clone)]
pub enum RotationPolicy {
    /// Signal NEWNYM before every request.
    PerRequest,
    /// Signal NEWNYM every `n` requests.
    PerBatch(u32),
    /// Signal NEWNYM every given duration (treated as manual for now).
    PerDuration(Duration),
    /// User calls [`TorPool::new_circuit`] explicitly.
    Manual,
}

// ---------------------------------------------------------------------------
// TorPool
// ---------------------------------------------------------------------------

/// A pool of Tor instances with automatic circuit rotation.
///
/// The pool round-robins across instances and applies the configured
/// [`RotationPolicy`] to decide when to signal NEWNYM for fresh circuits.
pub struct TorPool {
    manager: Arc<Mutex<TorManager>>,
    rotation: RotationPolicy,
    request_counter: AtomicU64,
    instance_index: AtomicU64,
}

/// Browser-egress configuration produced by [`TorPool::attach_browser`].
///
/// The `proxy_url` (e.g. `socks5h://127.0.0.1:9050`) is directly assignable to
/// `BrowserConfig.proxy`; `profile` carries the Tor Browser fingerprint to
/// apply to the session so browser TLS/JS/UA match a real Tor Browser.
pub struct TorBrowserEgress {
    /// SOCKS5h proxy URL for `BrowserConfig.proxy` (remote DNS, .onion-capable).
    pub proxy_url: String,
    /// Tor Browser stealth fingerprint to apply to the session.
    pub profile: StealthProfile,
}

/// Format a [`ProxyConfig`] as a browser `--proxy-server` URL, embedding the
/// SOCKS5 credentials (RFC 1929) so Tor's `IsolateSOCKSAuth` assigns that
/// stream its own circuit.
///
/// Returns e.g. `socks5://<user>:<pass>@127.0.0.1:9050` when auth is present,
/// or `socks5://127.0.0.1:9050` when not.
pub fn tor_proxy_url(cfg: &ProxyConfig) -> String {
    let addr = cfg.socks5_addr;
    match &cfg.auth {
        Some(a) => format!(
            "socks5://{}:{}@{}:{}",
            a.username,
            a.password,
            addr.ip(),
            addr.port()
        ),
        None => format!("socks5://{}:{}", addr.ip(), addr.port()),
    }
}

impl TorPool {
    /// Start `instances` Tor daemons and wrap them in a pool with the given
    /// rotation policy.
    pub async fn new(instances: usize, rotation: RotationPolicy) -> Result<Self, TorError> {
        let manager = TorManager::start(instances).await?;
        Ok(Self {
            manager: Arc::new(Mutex::new(manager)),
            rotation,
            request_counter: AtomicU64::new(0),
            instance_index: AtomicU64::new(0),
        })
    }

    /// Attach a Tor instance to browser egress.
    ///
    /// Picks the next round-robin instance, signals NEWNYM so the browser
    /// exits through a fresh circuit, applies the [`tor_browser_profile`]
    /// fingerprint adjustments, and returns a [`TorBrowserEgress`] whose
    /// `proxy_url` (e.g. `socks5h://127.0.0.1:9050`) can be assigned to
    /// `BrowserConfig.proxy`.
    ///
    /// **Circuit rotation** happens at `BrowserConfig` boundaries: call this
    /// once per browser launch so each launch exits through a different
    /// circuit (NEWNYM). The returned `profile` should be merged into the
    /// session's stealth profile before the browser is spawned.
    pub async fn attach_browser(&self) -> Result<TorBrowserEgress, TorError> {
        // Build + apply the Tor Browser fingerprint profile.
        let mut profile = tor_browser_profile();
        adjust_stealth_for_tor(&mut profile);

        let mut mgr = self.manager.lock().await;
        let n = mgr.count();
        if n == 0 {
            return Err(TorError::Protocol("no tor instances running".into()));
        }
        let idx = (self.instance_index.fetch_add(1, Ordering::Relaxed) % n as u64) as usize;

        // Always request a fresh circuit at the browser boundary (NEWNYM).
        let instance = &mut mgr.instances_mut()[idx];
        let ctrl = instance.connect_control().await?;
        ctrl.signal_newnym().await?;
        let proxy_url = format!("socks5h://127.0.0.1:{}", instance.socks_port);
        drop(mgr);

        Ok(TorBrowserEgress { proxy_url, profile })
    }

    /// Obtain a [`ProxyConfig`] for the next Tor instance, applying the
    /// rotation policy to decide whether to request a fresh circuit first.
    ///
    /// Instance selection is round-robin across all running instances.
    pub async fn fresh_circuit(&self) -> Result<ProxyConfig, TorError> {
        let count = self.request_counter.fetch_add(1, Ordering::Relaxed);

        let mut mgr = self.manager.lock().await;
        let n = mgr.count();
        if n == 0 {
            return Err(TorError::Protocol("no tor instances running".into()));
        }

        let idx = (self.instance_index.fetch_add(1, Ordering::Relaxed) % n as u64) as usize;

        // Apply rotation policy.
        match &self.rotation {
            RotationPolicy::PerRequest => {
                let instance = &mut mgr.instances_mut()[idx];
                let ctrl = instance.connect_control().await?;
                ctrl.signal_newnym().await?;
            }
            RotationPolicy::PerBatch(batch_size) => {
                if *batch_size > 0 && count % (*batch_size as u64) == 0 {
                    let instance = &mut mgr.instances_mut()[idx];
                    let ctrl = instance.connect_control().await?;
                    ctrl.signal_newnym().await?;
                }
            }
            RotationPolicy::PerDuration(_) | RotationPolicy::Manual => {
                // No automatic rotation.
            }
        }

        let socks_port = mgr.instances()[idx].socks_port;
        let socks5_addr: SocketAddr = ([127, 0, 0, 1], socks_port).into();

        Ok(ProxyConfig {
            socks5_addr,
            tor_mode: true,
            auth: None,
        })
    }

    /// Return a [`ProxyConfig`] with unique SOCKS5 authentication credentials
    /// so that Tor's `IsolateSOCKSAuth` gives this stream its own circuit.
    ///
    /// The username is the caller-supplied `stream_id` and the password is a
    /// random hex string, ensuring each call gets an isolated circuit.
    pub async fn isolate(&self, stream_id: &str) -> Result<ProxyConfig, TorError> {
        let mgr = self.manager.lock().await;
        let n = mgr.count();
        if n == 0 {
            return Err(TorError::Protocol("no tor instances running".into()));
        }

        let idx = (self.instance_index.fetch_add(1, Ordering::Relaxed) % n as u64) as usize;
        let socks_port = mgr.instances()[idx].socks_port;
        let socks5_addr: SocketAddr = ([127, 0, 0, 1], socks_port).into();

        Ok(ProxyConfig {
            socks5_addr,
            tor_mode: true,
            auth: Some(ProxyAuth {
                username: stream_id.to_owned(),
                password: rand_hex_16(),
            }),
        })
    }

    /// Signal NEWNYM on **all** running instances, requesting fresh circuits.
    ///
    /// Honest when the pool is empty (after [`TorPool::stop`] or a failed
    /// start): returns an error instead of silently reporting success — a
    /// `Ok(())` here MUST mean a real NEWNYM was signaled on at least one
    /// instance.
    pub async fn new_circuit(&self) -> Result<(), TorError> {
        let mut mgr = self.manager.lock().await;
        let n = mgr.count();
        if n == 0 {
            return Err(TorError::Protocol(
                "no tor instances running — cannot rotate circuits".into(),
            ));
        }
        for i in 0..n {
            let instance = &mut mgr.instances_mut()[i];
            let ctrl = instance.connect_control().await?;
            ctrl.signal_newnym().await?;
        }
        Ok(())
    }

    /// Query the exit IP address of a specific Tor instance.
    pub async fn exit_ip(&self, instance_idx: usize) -> Result<IpAddr, TorError> {
        let mut mgr = self.manager.lock().await;
        let instances = mgr.instances_mut();
        if instance_idx >= instances.len() {
            return Err(TorError::Protocol(format!(
                "instance index {instance_idx} out of range (have {})",
                instances.len()
            )));
        }
        let ctrl = instances[instance_idx].connect_control().await?;
        ctrl.get_exit_ip().await
    }

    /// Stop all managed Tor instances.
    pub async fn stop(&self) {
        let mut mgr = self.manager.lock().await;
        mgr.stop().await;
    }
}

// ---------------------------------------------------------------------------
// External-daemon rotation (unified pool surface)
// ---------------------------------------------------------------------------

/// Rotate the circuit of a daemon this pool did **not** spawn (system Tor or
/// any external local instance) by issuing a real `SIGNAL NEWNYM` over its
/// control port.
///
/// This is the single rotation primitive the stdlib `net.TorPool.new_circuit`
/// facade and `net.tor_new_circuit` delegate to, so .tl callers share one
/// rotation API with the native pool regardless of which personality they
/// reached. Authentication uses [`AuthMethod::AutoDetect`] (extended to cover
/// managed-instance data dirs and `/tmp/tor_data`); when no daemon answers or
/// authentication fails, an honest error is returned — rotation is never
/// claimed otherwise.
pub async fn rotate_external_daemon(control_addr: SocketAddr) -> Result<(), TorError> {
    let mut ctrl = TorControlPort::connect(control_addr).await?;
    ctrl.authenticate(AuthMethod::AutoDetect).await?;
    ctrl.signal_newnym().await
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Generate a 16-character hex string derived from the current system time.
///
/// This is used to produce unique SOCKS auth passwords for stream isolation.
/// It is **not** cryptographically secure — it only needs to be unique per
/// call so that Tor assigns a distinct circuit.
fn rand_hex_16() -> String {
    use std::time::SystemTime;
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{:016x}", nanos)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_policy_constructible() {
        let _a = RotationPolicy::PerRequest;
        let _b = RotationPolicy::PerBatch(10);
        let _c = RotationPolicy::PerDuration(Duration::from_secs(60));
        let _d = RotationPolicy::Manual;
    }

    #[test]
    fn rand_hex_16_is_16_chars() {
        let hex = rand_hex_16();
        assert_eq!(hex.len(), 16, "expected 16 hex chars, got {}: {hex}", hex.len());
        assert!(
            hex.chars().all(|c| c.is_ascii_hexdigit()),
            "expected all hex digits, got: {hex}"
        );
    }

    #[test]
    fn tor_proxy_url_formats_with_and_without_auth() {
        let no_auth = ProxyConfig {
            socks5_addr: ([127, 0, 0, 1], 9050).into(),
            tor_mode: true,
            auth: None,
        };
        assert_eq!(tor_proxy_url(&no_auth), "socks5://127.0.0.1:9050");

        let with_auth = ProxyConfig {
            socks5_addr: ([127, 0, 0, 1], 9052).into(),
            tor_mode: true,
            auth: Some(ProxyAuth {
                username: "example.com".into(),
                password: "deadbeefdeadbeef".into(),
            }),
        };
        let url = tor_proxy_url(&with_auth);
        assert_eq!(
            url,
            "socks5://example.com:deadbeefdeadbeef@127.0.0.1:9052"
        );
        // The SOCKS username (RFC 1929) must carry the stream/domain id so Tor's
        // IsolateSOCKSAuth assigns a distinct circuit per domain.
        assert!(
            url.starts_with("socks5://example.com:"),
            "domain id must be the SOCKS username in the proxy URL: {url}"
        );
    }
}
