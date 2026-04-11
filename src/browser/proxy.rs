//! Proxy rotation with residential/mobile/Tor/datacenter fallback chain.
//!
//! Supports sticky sessions per domain, health checking, geographic targeting,
//! and automatic IP rotation via airplane mode on mobile proxies.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ─────────────────────────────────────────────────────────────────────────────
// Types
// ─────────────────────────────────────────────────────────────────────────────

/// Proxy quality tier — tried in order from best to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProxyTier {
    /// Mobile carrier IPs (T-Mobile, AT&T, Verizon). Highest trust.
    Mobile,
    /// Residential IPs from real home ISPs. High trust.
    Residential,
    /// ISP proxies — datacenter speed, residential ASN.
    Isp,
    /// Standard datacenter proxies. Low trust but fast.
    Datacenter,
    /// Tor exit nodes. Free but often blocked.
    Tor,
    /// Direct connection — no proxy.
    Direct,
}

impl ProxyTier {
    pub fn name(&self) -> &'static str {
        match self {
            ProxyTier::Mobile => "mobile",
            ProxyTier::Residential => "residential",
            ProxyTier::Isp => "isp",
            ProxyTier::Datacenter => "datacenter",
            ProxyTier::Tor => "tor",
            ProxyTier::Direct => "direct",
        }
    }

    /// All tiers in fallback order.
    pub fn fallback_chain() -> &'static [ProxyTier] {
        &[
            ProxyTier::Mobile,
            ProxyTier::Residential,
            ProxyTier::Isp,
            ProxyTier::Datacenter,
            ProxyTier::Tor,
            ProxyTier::Direct,
        ]
    }
}

/// A proxy endpoint.
#[derive(Debug, Clone)]
pub struct ProxyEntry {
    /// URL: socks5://host:port, http://host:port, https://host:port
    pub url: String,
    /// Quality tier.
    pub tier: ProxyTier,
    /// Optional country code (e.g., "US", "GB", "DE").
    pub country: Option<String>,
    /// Optional label for identification.
    pub label: String,
}

/// Health status of a proxy.
#[derive(Debug, Clone)]
pub struct ProxyHealth {
    pub alive: bool,
    pub last_check: Instant,
    pub avg_latency_ms: f64,
    pub success_count: u64,
    pub fail_count: u64,
    pub consecutive_fail: u32,
    /// Domains that have blocked this IP.
    pub banned_domains: HashSet<String>,
}

impl ProxyHealth {
    pub fn new() -> Self {
        Self {
            alive: true,
            last_check: Instant::now(),
            avg_latency_ms: 0.0,
            success_count: 0,
            fail_count: 0,
            consecutive_fail: 0,
            banned_domains: HashSet::new(),
        }
    }

    pub fn success_rate(&self) -> f64 {
        let total = self.success_count + self.fail_count;
        if total == 0 { return 1.0; }
        self.success_count as f64 / total as f64
    }

    pub fn score(&self) -> f64 {
        let rate = self.success_rate();
        let latency_score = 1.0 - (self.avg_latency_ms / 10000.0).min(1.0);
        let fresh = if self.last_check.elapsed() < Duration::from_secs(120) { 1.0 } else { 0.5 };
        rate * 0.6 + latency_score * 0.3 + fresh * 0.1
    }

    pub fn record_success(&mut self, latency_ms: f64) {
        self.alive = true;
        self.success_count += 1;
        self.consecutive_fail = 0;
        self.last_check = Instant::now();
        // Exponential moving average
        self.avg_latency_ms = self.avg_latency_ms * 0.8 + latency_ms * 0.2;
    }

    pub fn record_failure(&mut self, domain: Option<&str>) {
        self.fail_count += 1;
        self.consecutive_fail += 1;
        self.last_check = Instant::now();
        if self.consecutive_fail >= 5 {
            self.alive = false;
        }
        if let Some(d) = domain {
            self.banned_domains.insert(d.to_string());
        }
    }
}

/// A sticky session — same proxy for a domain during a time window.
#[derive(Debug, Clone)]
pub struct StickySession {
    pub proxy_index: usize,
    pub domain: String,
    pub started: Instant,
    pub duration: Duration,
    pub request_count: u32,
}

impl StickySession {
    pub fn is_valid(&self) -> bool {
        self.started.elapsed() < self.duration
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Proxy Pool
// ─────────────────────────────────────────────────────────────────────────────

/// Multi-tier proxy pool with fallback, health checking, and sticky sessions.
pub struct ProxyPool {
    pub(crate) proxies: Vec<ProxyEntry>,
    pub(crate) health: Vec<ProxyHealth>,
    /// Sticky sessions per domain.
    pub(crate) sticky: HashMap<String, StickySession>,
    /// Round-robin index per tier.
    robin_index: HashMap<ProxyTier, AtomicUsize>,
    /// Cooldown: (domain, proxy_index) → last used time.
    domain_cooldown: HashMap<(String, usize), Instant>,
    /// Default sticky session duration.
    pub sticky_duration: Duration,
    /// Per-domain cooldown before reusing same proxy.
    pub domain_cooldown_secs: u64,
    /// Total requests routed.
    pub total_requests: AtomicU64,
}

impl ProxyPool {
    pub fn new() -> Self {
        Self {
            proxies: Vec::new(),
            health: Vec::new(),
            sticky: HashMap::new(),
            robin_index: HashMap::new(),
            domain_cooldown: HashMap::new(),
            sticky_duration: Duration::from_secs(300), // 5 min default
            domain_cooldown_secs: 1800,                // 30 min default
            total_requests: AtomicU64::new(0),
        }
    }

    /// Add a proxy to the pool.
    pub fn add(&mut self, entry: ProxyEntry) {
        let tier = entry.tier;
        self.proxies.push(entry);
        self.health.push(ProxyHealth::new());
        self.robin_index.entry(tier).or_insert_with(|| AtomicUsize::new(0));
    }

    /// Add multiple proxies from a list of URL strings with a given tier.
    pub fn add_list(&mut self, urls: &[&str], tier: ProxyTier) {
        for url in urls {
            self.add(ProxyEntry {
                url: url.to_string(),
                tier,
                country: None,
                label: String::new(),
            });
        }
    }

    /// Add Tor SOCKS proxies (auto-generated from instance count).
    pub fn add_tor_instances(&mut self, count: usize, base_port: u16) {
        for i in 0..count {
            let port = base_port + (i as u16) * 2;
            self.add(ProxyEntry {
                url: format!("socks5://127.0.0.1:{port}"),
                tier: ProxyTier::Tor,
                country: None,
                label: format!("tor-{i}"),
            });
        }
    }

    /// Total proxies in pool.
    pub fn len(&self) -> usize {
        self.proxies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.proxies.is_empty()
    }

    /// Get proxies by tier.
    pub fn by_tier(&self, tier: ProxyTier) -> Vec<(usize, &ProxyEntry)> {
        self.proxies.iter().enumerate()
            .filter(|(_, p)| p.tier == tier)
            .collect()
    }

    /// Get the best proxy for a domain, using sticky sessions and fallback.
    pub fn get_proxy(&mut self, domain: &str) -> Option<&ProxyEntry> {
        self.total_requests.fetch_add(1, Ordering::Relaxed);

        // Check for valid sticky session
        if let Some(session) = self.sticky.get(domain) {
            if session.is_valid() {
                let idx = session.proxy_index;
                if self.health[idx].alive && !self.health[idx].banned_domains.contains(domain) {
                    return Some(&self.proxies[idx]);
                }
            }
        }

        // Try each tier in fallback order
        for tier in ProxyTier::fallback_chain() {
            let candidates: Vec<usize> = self.proxies.iter().enumerate()
                .filter(|(i, p)| {
                    p.tier == *tier
                    && self.health[*i].alive
                    && !self.health[*i].banned_domains.contains(domain)
                    && self.health[*i].score() > 0.3
                })
                .map(|(i, _)| i)
                .collect();

            if candidates.is_empty() {
                continue;
            }

            // Round-robin within tier
            let robin = self.robin_index.entry(*tier).or_insert_with(|| AtomicUsize::new(0));
            let idx_in_tier = robin.fetch_add(1, Ordering::Relaxed) % candidates.len();
            let proxy_idx = candidates[idx_in_tier];

            // Create sticky session
            self.sticky.insert(domain.to_string(), StickySession {
                proxy_index: proxy_idx,
                domain: domain.to_string(),
                started: Instant::now(),
                duration: self.sticky_duration,
                request_count: 0,
            });

            return Some(&self.proxies[proxy_idx]);
        }

        None // All tiers exhausted
    }

    /// Get proxy for a domain with geographic preference.
    pub fn get_proxy_geo(&mut self, domain: &str, country: &str) -> Option<&ProxyEntry> {
        // Try geo-matched first
        for tier in ProxyTier::fallback_chain() {
            let geo_match: Vec<usize> = self.proxies.iter().enumerate()
                .filter(|(i, p)| {
                    p.tier == *tier
                    && self.health[*i].alive
                    && p.country.as_deref() == Some(country)
                })
                .map(|(i, _)| i)
                .collect();

            if !geo_match.is_empty() {
                let idx = geo_match[0]; // Simple first-match for geo
                return Some(&self.proxies[idx]);
            }
        }

        // Fall back to any proxy
        self.get_proxy(domain)
    }

    /// Report a successful request through a proxy.
    pub fn report_success(&mut self, proxy_url: &str, latency_ms: f64) {
        if let Some(idx) = self.proxies.iter().position(|p| p.url == proxy_url) {
            self.health[idx].record_success(latency_ms);
        }
    }

    /// Report a failed/blocked request through a proxy.
    pub fn report_failure(&mut self, proxy_url: &str, domain: &str) {
        if let Some(idx) = self.proxies.iter().position(|p| p.url == proxy_url) {
            self.health[idx].record_failure(Some(domain));

            // If proxy is dead, invalidate sticky sessions using it
            if !self.health[idx].alive {
                self.sticky.retain(|_, s| s.proxy_index != idx);
            }
        }
    }

    /// Get health summary for all proxies.
    pub fn health_summary(&self) -> Vec<(&ProxyEntry, &ProxyHealth)> {
        self.proxies.iter().zip(self.health.iter()).collect()
    }

    /// Count alive proxies per tier.
    pub fn alive_by_tier(&self) -> HashMap<ProxyTier, usize> {
        let mut counts = HashMap::new();
        for (i, p) in self.proxies.iter().enumerate() {
            if self.health[i].alive {
                *counts.entry(p.tier).or_insert(0) += 1;
            }
        }
        counts
    }

    /// Expire old sticky sessions and domain cooldowns.
    pub fn cleanup(&mut self) {
        self.sticky.retain(|_, s| s.is_valid());
        let cutoff = Duration::from_secs(self.domain_cooldown_secs);
        self.domain_cooldown.retain(|_, t| t.elapsed() < cutoff);
    }

    /// Reset health for a specific proxy (e.g., after IP rotation).
    pub fn reset_health(&mut self, proxy_url: &str) {
        if let Some(idx) = self.proxies.iter().position(|p| p.url == proxy_url) {
            self.health[idx] = ProxyHealth::new();
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Background Health Checker
// ─────────────────────────────────────────────────────────────────────────────

/// Check a single proxy by making a lightweight HTTP request through it.
///
/// For SOCKS5 proxies, connects via SOCKS5 handshake then sends HTTP.
/// For HTTP proxies, sends a CONNECT-style request.
/// Returns `Ok(latency_ms)` on success, `Err(reason)` on failure.
async fn check_proxy_health(proxy_url: &str) -> Result<f64, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let start = Instant::now();
    let timeout = Duration::from_secs(10);

    // Parse proxy URL: socks5://host:port or http://host:port
    let url_lower = proxy_url.to_lowercase();
    let (is_socks5, addr) = if let Some(rest) = url_lower.strip_prefix("socks5://") {
        (true, rest.to_string())
    } else if let Some(rest) = url_lower.strip_prefix("http://") {
        (false, rest.to_string())
    } else if let Some(rest) = url_lower.strip_prefix("https://") {
        (false, rest.to_string())
    } else {
        return Err(format!("unsupported proxy scheme: {proxy_url}"));
    };

    // Connect to proxy with timeout
    let stream = tokio::time::timeout(timeout, TcpStream::connect(&addr))
        .await
        .map_err(|_| "connection timeout".to_string())?
        .map_err(|e| format!("connect failed: {e}"))?;

    if is_socks5 {
        // SOCKS5 handshake (no auth)
        let mut stream = stream;

        // Greeting: VER=5, NMETHODS=1, METHOD=0 (no auth)
        stream.write_all(&[0x05, 0x01, 0x00]).await
            .map_err(|e| format!("socks5 greeting write: {e}"))?;

        let mut buf = [0u8; 2];
        stream.read_exact(&mut buf).await
            .map_err(|e| format!("socks5 greeting read: {e}"))?;
        if buf[0] != 0x05 || buf[1] != 0x00 {
            return Err(format!("socks5 auth rejected: {:02x}{:02x}", buf[0], buf[1]));
        }

        // Connect request to httpbin.org:80
        // VER=5, CMD=1(connect), RSV=0, ATYP=3(domain)
        let target_host = b"httpbin.org";
        let target_port: u16 = 80;
        let mut req = vec![0x05, 0x01, 0x00, 0x03, target_host.len() as u8];
        req.extend_from_slice(target_host);
        req.push((target_port >> 8) as u8);
        req.push((target_port & 0xff) as u8);

        stream.write_all(&req).await
            .map_err(|e| format!("socks5 connect write: {e}"))?;

        // Read SOCKS5 reply (at least 10 bytes for IPv4 bind address)
        let mut reply = [0u8; 10];
        stream.read_exact(&mut reply).await
            .map_err(|e| format!("socks5 connect read: {e}"))?;
        if reply[1] != 0x00 {
            return Err(format!("socks5 connect failed: status={}", reply[1]));
        }

        // Send a minimal HTTP request through the tunnel
        let http_req = b"GET /ip HTTP/1.1\r\nHost: httpbin.org\r\nConnection: close\r\n\r\n";
        stream.write_all(http_req).await
            .map_err(|e| format!("http write: {e}"))?;

        // Read response (just enough to confirm it works)
        let mut resp_buf = vec![0u8; 512];
        let n = tokio::time::timeout(Duration::from_secs(8), stream.read(&mut resp_buf))
            .await
            .map_err(|_| "http read timeout".to_string())?
            .map_err(|e| format!("http read: {e}"))?;

        if n == 0 {
            return Err("empty response".to_string());
        }
        let resp_str = String::from_utf8_lossy(&resp_buf[..n]);
        if !resp_str.contains("200") && !resp_str.contains("HTTP/1.") {
            return Err(format!("unexpected response: {}", &resp_str[..resp_str.len().min(80)]));
        }
    } else {
        // HTTP proxy: use CONNECT-style or plain GET
        let mut stream = stream;
        let http_req = b"GET http://httpbin.org/ip HTTP/1.1\r\nHost: httpbin.org\r\nConnection: close\r\n\r\n";
        stream.write_all(http_req).await
            .map_err(|e| format!("http write: {e}"))?;

        let mut resp_buf = vec![0u8; 512];
        let n = tokio::time::timeout(Duration::from_secs(8), stream.read(&mut resp_buf))
            .await
            .map_err(|_| "http read timeout".to_string())?
            .map_err(|e| format!("http read: {e}"))?;

        if n == 0 {
            return Err("empty response".to_string());
        }
        let resp_str = String::from_utf8_lossy(&resp_buf[..n]);
        if !resp_str.contains("200") && !resp_str.contains("HTTP/1.") {
            return Err(format!("unexpected response: {}", &resp_str[..resp_str.len().min(80)]));
        }
    }

    let latency = start.elapsed().as_secs_f64() * 1000.0;
    Ok(latency)
}

impl ProxyPool {
    /// Spawn a background tokio task that periodically health-checks all proxies.
    ///
    /// Every `interval_secs`, each proxy is tested with a lightweight HTTP request
    /// through the proxy tunnel. Health scores are updated based on response time
    /// and success/failure. Proxies with >80% failure rate are marked dead and
    /// removed from the active pool.
    ///
    /// The pool must be wrapped in `Arc<Mutex<ProxyPool>>` for shared access.
    /// Returns a `JoinHandle` that can be used to abort the background task.
    pub fn start_health_check(
        pool: Arc<Mutex<ProxyPool>>,
        interval_secs: u64,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;

                // Snapshot the proxy URLs and indices to check
                let proxies_to_check: Vec<(usize, String)> = {
                    let pool_guard = pool.lock().unwrap();
                    pool_guard.proxies.iter().enumerate()
                        .map(|(i, p)| (i, p.url.clone()))
                        .collect()
                };

                if proxies_to_check.is_empty() {
                    continue;
                }

                // Check each proxy concurrently (up to 20 at a time)
                let semaphore = Arc::new(tokio::sync::Semaphore::new(20));
                let results: Arc<Mutex<Vec<(usize, Result<f64, String>)>>> =
                    Arc::new(Mutex::new(Vec::new()));

                let mut handles = Vec::new();
                for (idx, proxy_url) in proxies_to_check {
                    let sem = semaphore.clone();
                    let res = results.clone();
                    let url = proxy_url.clone();

                    let handle = tokio::spawn(async move {
                        let _permit = sem.acquire().await.unwrap();
                        let result = check_proxy_health(&url).await;
                        res.lock().unwrap().push((idx, result));
                    });
                    handles.push(handle);
                }

                // Wait for all checks to complete
                for handle in handles {
                    let _ = handle.await;
                }

                // Apply results to the pool
                let check_results: Vec<(usize, Result<f64, String>)> = {
                    let guard = results.lock().unwrap();
                    guard.clone()
                };

                let mut pool_guard = pool.lock().unwrap();

                // Track indices to remove (dead proxies)
                let mut dead_indices: Vec<usize> = Vec::new();

                for (idx, result) in &check_results {
                    let idx = *idx;
                    if idx >= pool_guard.health.len() {
                        continue;
                    }

                    match result {
                        Ok(latency_ms) => {
                            pool_guard.health[idx].record_success(*latency_ms);
                        }
                        Err(_) => {
                            pool_guard.health[idx].record_failure(None);
                        }
                    }

                    // Check if proxy has >80% failure rate and mark dead
                    let health = &pool_guard.health[idx];
                    let total = health.success_count + health.fail_count;
                    if total >= 5 {
                        let failure_rate = health.fail_count as f64 / total as f64;
                        if failure_rate > 0.80 {
                            pool_guard.health[idx].alive = false;
                            dead_indices.push(idx);
                        }
                    }
                }

                // Remove dead proxies from the pool (iterate in reverse to preserve indices)
                dead_indices.sort_unstable();
                dead_indices.dedup();
                for &idx in dead_indices.iter().rev() {
                    if idx < pool_guard.proxies.len() {
                        let removed_url = pool_guard.proxies[idx].url.clone();
                        pool_guard.proxies.remove(idx);
                        pool_guard.health.remove(idx);

                        // Invalidate sticky sessions that reference this or later indices
                        pool_guard.sticky.retain(|_, s| {
                            if s.proxy_index == idx {
                                return false;
                            }
                            // Adjust indices for entries after the removed one
                            if s.proxy_index > idx {
                                // Note: we can't mutate through retain, so we just
                                // invalidate sessions with shifted indices to be safe
                                return false;
                            }
                            true
                        });

                        eprintln!(
                            "[tallow] proxy health: removed dead proxy {} (>80% failure rate)",
                            removed_url
                        );
                    }
                }

                // Also run periodic cleanup of expired sticky sessions
                pool_guard.cleanup();
            }
        })
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Mobile proxy IP rotation helper
// ─────────────────────────────────────────────────────────────────────────────

/// Instructions for rotating mobile proxy IP via airplane mode.
/// This is used when the mobile proxy is controlled via ADB.
pub struct MobileRotation;

impl MobileRotation {
    /// ADB command to toggle airplane mode for IP rotation.
    pub fn adb_rotation_commands() -> Vec<&'static str> {
        vec![
            "adb shell cmd connectivity airplane-mode enable",
            "sleep 3",
            "adb shell cmd connectivity airplane-mode disable",
            "sleep 8", // Wait for reconnect + new IP assignment
        ]
    }

    /// Estimated time for a full airplane mode rotation cycle.
    pub fn rotation_duration() -> Duration {
        Duration::from_secs(11) // 3s off + 8s reconnect
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Free proxy list scraper
// ─────────────────────────────────────────────────────────────────────────────

/// Known free proxy list sources.
pub const FREE_PROXY_SOURCES: &[&str] = &[
    "https://api.proxyscrape.com/v2/?request=displayproxies&protocol=socks5&timeout=5000&country=all",
    "https://raw.githubusercontent.com/TheSpeedX/PROXY-List/master/socks5.txt",
    "https://raw.githubusercontent.com/ShiftyTR/Proxy-List/master/socks5.txt",
    "https://raw.githubusercontent.com/monosans/proxy-list/main/proxies/socks5.txt",
];

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_pool_basic() {
        let mut pool = ProxyPool::new();
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.1:1080".into(),
            tier: ProxyTier::Residential,
            country: Some("US".into()),
            label: "res-1".into(),
        });
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.2:1080".into(),
            tier: ProxyTier::Datacenter,
            country: Some("US".into()),
            label: "dc-1".into(),
        });

        assert_eq!(pool.len(), 2);
        assert!(!pool.is_empty());

        // Should prefer residential
        let proxy = pool.get_proxy("example.com").unwrap();
        assert_eq!(proxy.tier, ProxyTier::Residential);
    }

    #[test]
    fn proxy_fallback_on_failure() {
        let mut pool = ProxyPool::new();
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.1:1080".into(),
            tier: ProxyTier::Residential,
            country: None,
            label: "res-1".into(),
        });
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.2:1080".into(),
            tier: ProxyTier::Datacenter,
            country: None,
            label: "dc-1".into(),
        });

        // Kill residential proxy
        for _ in 0..6 {
            pool.report_failure("socks5://10.0.0.1:1080", "amazon.com");
        }

        // Should fall back to datacenter
        let proxy = pool.get_proxy("amazon.com").unwrap();
        assert_eq!(proxy.tier, ProxyTier::Datacenter);
    }

    #[test]
    fn sticky_session() {
        let mut pool = ProxyPool::new();
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.1:1080".into(),
            tier: ProxyTier::Residential,
            country: None,
            label: "res-1".into(),
        });
        pool.add(ProxyEntry {
            url: "socks5://10.0.0.2:1080".into(),
            tier: ProxyTier::Residential,
            country: None,
            label: "res-2".into(),
        });

        let first = pool.get_proxy("walmart.com").unwrap().url.clone();
        let second = pool.get_proxy("walmart.com").unwrap().url.clone();

        // Sticky session: same proxy for same domain
        assert_eq!(first, second);
    }

    #[test]
    fn health_scoring() {
        let mut h = ProxyHealth::new();
        assert!(h.score() > 0.8);

        for _ in 0..10 {
            h.record_success(100.0);
        }
        assert!(h.score() > 0.8);

        for _ in 0..50 {
            h.record_failure(None);
        }
        assert!(h.score() < 0.5);
    }

    #[test]
    fn tor_instances() {
        let mut pool = ProxyPool::new();
        pool.add_tor_instances(3, 9050);
        assert_eq!(pool.len(), 3);

        let tor_proxies = pool.by_tier(ProxyTier::Tor);
        assert_eq!(tor_proxies.len(), 3);
        assert_eq!(tor_proxies[0].1.url, "socks5://127.0.0.1:9050");
        assert_eq!(tor_proxies[1].1.url, "socks5://127.0.0.1:9052");
        assert_eq!(tor_proxies[2].1.url, "socks5://127.0.0.1:9054");
    }

    #[test]
    fn alive_by_tier() {
        let mut pool = ProxyPool::new();
        pool.add_list(&["socks5://a:1", "socks5://b:1"], ProxyTier::Residential);
        pool.add_list(&["socks5://c:1"], ProxyTier::Datacenter);

        let counts = pool.alive_by_tier();
        assert_eq!(counts[&ProxyTier::Residential], 2);
        assert_eq!(counts[&ProxyTier::Datacenter], 1);
    }

    #[test]
    fn fallback_chain_order() {
        let chain = ProxyTier::fallback_chain();
        assert_eq!(chain[0], ProxyTier::Mobile);
        assert_eq!(chain[1], ProxyTier::Residential);
        assert_eq!(chain[5], ProxyTier::Direct);
    }
}
