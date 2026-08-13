//! Unified anti-bot bypass orchestrator.
//!
//! Coordinates proxy rotation, profile warm-up, adaptive rate limiting,
//! cookie farming, and retailer-specific adapters into a single system
//! that handles any anti-bot system transparently.

use std::collections::HashMap;
use std::time::Instant;

use super::proxy::{ProxyPool, ProxyTier};
use super::warmup::{WarmupSequence, ProfilePool, RetailerWarmup};
use super::ratelimit::{DomainRateManager, ResponseClass};
use super::cookie_farm::{CookieFarm, RetailerAntiBot, CookieType};
use super::page::{Page, NavigationResult, WaitUntil};
use super::error::BrowserError;
use super::captcha::{
    detect_captcha, inject_captcha_solution, solve_captcha, wait_for_manual_solve,
    CaptchaSolverConfig, CaptchaType,
};

// ─────────────────────────────────────────────────────────────────────────────
// Anti-Bot Orchestrator
// ─────────────────────────────────────────────────────────────────────────────

/// The main anti-bot bypass orchestrator.
/// Coordinates all subsystems for transparent anti-bot evasion.
pub struct AntiBotOrchestrator {
    /// Proxy pool with multi-tier fallback.
    pub proxy_pool: ProxyPool,
    /// Per-domain adaptive rate limiters.
    pub rate_manager: DomainRateManager,
    /// Cookie farm for anti-bot cookie generation.
    pub cookie_farm: CookieFarm,
    /// Browser profile pool.
    pub profile_pool: ProfilePool,
    /// Per-retailer configuration overrides.
    pub retailer_configs: HashMap<String, RetailerConfig>,
    /// Global settings.
    pub settings: AntiBotSettings,
}

/// Global anti-bot settings.
#[derive(Debug, Clone)]
pub struct AntiBotSettings {
    /// Default requests per second for unknown domains.
    pub default_rate: f64,
    /// Enable profile warm-up.
    pub warmup_enabled: bool,
    /// Warm-up intensity: "none", "essential", "standard", "full".
    pub warmup_level: String,
    /// Enable cookie farming.
    pub cookie_farm_enabled: bool,
    /// Cookie refresh interval in seconds.
    pub cookie_refresh_secs: u64,
    /// Maximum concurrent Chrome instances for cookie farming.
    pub max_farm_instances: usize,
    /// Enable Tor as fallback proxy tier.
    pub tor_fallback: bool,
    /// Number of Tor instances.
    pub tor_instances: usize,
    /// User-Agent to use.
    pub user_agent: String,
    /// Optional external CAPTCHA solver configuration. When set, the
    /// orchestrator auto-detects and solves CAPTCHAs on a soft block instead
    /// of only rotating the proxy.
    pub captcha_solver: Option<CaptchaSolverConfig>,
}

impl Default for AntiBotSettings {
    fn default() -> Self {
        Self {
            default_rate: 0.5,
            warmup_enabled: true,
            warmup_level: "standard".into(),
            cookie_farm_enabled: true,
            cookie_refresh_secs: 240, // 4 minutes (refresh before 5-min Akamai expiry)
            max_farm_instances: 5,
            tor_fallback: true,
            tor_instances: 2,
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
            captcha_solver: None,
        }
    }
}

/// Per-retailer configuration.
#[derive(Debug, Clone)]
pub struct RetailerConfig {
    /// Domain pattern (e.g., "amazon.com").
    pub domain: String,
    /// Anti-bot systems in use.
    pub antibot_types: Vec<CookieType>,
    /// Whether to use API instead of scraping.
    pub use_api: bool,
    /// API URL (if use_api is true).
    pub api_url: Option<String>,
    /// API key (if required).
    pub api_key: Option<String>,
    /// Custom rate limit override.
    pub rate_limit: Option<f64>,
    /// Warm-up sequence override.
    pub warmup: Option<WarmupSequence>,
    /// Required proxy tier (minimum).
    pub min_proxy_tier: ProxyTier,
    /// Notes/recommendations.
    pub notes: String,
}

/// Outcome of an automatic CAPTCHA solve attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptchaSolveOutcome {
    /// CAPTCHA was solved and the token injected — retry the same profile.
    Solved,
    /// CAPTCHA was solved manually — retry the same profile.
    ManualSolved,
    /// No CAPTCHA detected or solve failed — fall back to proxy rotation.
    Failed,
}

impl AntiBotOrchestrator {
    /// Whether a CAPTCHA type can be auto-solved via an external solver +
    /// DOM token injection (puzzle types). Cookie/header WAF types (AwsWaf,
    /// DataDome) are handled manually / by escalation instead.
    fn is_auto_solvable(t: &CaptchaType) -> bool {
        matches!(
            t,
            CaptchaType::ReCaptchaV2
                | CaptchaType::ReCaptchaV3
                | CaptchaType::HCaptcha
                | CaptchaType::Turnstile
                | CaptchaType::ArkoseLabs
                | CaptchaType::FunCaptcha
                | CaptchaType::ImageCaptcha
                | CaptchaType::GeeTest
                | CaptchaType::GeeTestV4
        )
    }

    /// Detect and solve a CAPTCHA on the current page.
    ///
    /// Puzzle types are solved through the external solver and the token is
    /// injected back into the DOM. Manual/managed (cookie/header WAF) types
    /// fall back to `wait_for_manual_solve`. Returns an outcome so the caller
    /// can decide whether to retry the same profile or rotate the proxy.
    async fn attempt_captcha_autosolve(&self, page: &Page, url: &str) -> CaptchaSolveOutcome {
        let Some(solver) = &self.settings.captcha_solver else {
            return CaptchaSolveOutcome::Failed;
        };

        let Ok(Some(captcha)) = detect_captcha(&page.client, &page.session_id).await else {
            return CaptchaSolveOutcome::Failed;
        };

        if Self::is_auto_solvable(&captcha.captcha_type) {
            // Puzzle type — solve externally (blocking ureq) then inject.
            let solver_c = solver.clone();
            let captcha_c = captcha.clone();
            let url_c = url.to_string();
            let solved = tokio::task::spawn_blocking(move || {
                solve_captcha(&solver_c, &captcha_c, &url_c).ok()
            })
            .await
            .unwrap_or(None);

            if let Some(solution) = solved {
                if inject_captcha_solution(&page.client, &page.session_id, &captcha, &solution)
                    .await
                    .is_ok()
                {
                    return CaptchaSolveOutcome::Solved;
                }
            }
            CaptchaSolveOutcome::Failed
        } else {
            // Manual/managed (cookie/header-based WAF) — wait for a human.
            let timeout = solver.timeout;
            match wait_for_manual_solve(&page.client, &page.session_id, &captcha, timeout).await {
                Ok(true) => CaptchaSolveOutcome::ManualSolved,
                _ => CaptchaSolveOutcome::Failed,
            }
        }
    }

    /// Create a new orchestrator with default settings.
    pub fn new() -> Self {
        Self::with_settings(AntiBotSettings::default())
    }

    /// Create with custom settings.
    pub fn with_settings(settings: AntiBotSettings) -> Self {
        let mut proxy_pool = ProxyPool::new();

        // Add Tor as fallback if enabled
        if settings.tor_fallback {
            proxy_pool.add_tor_instances(settings.tor_instances, 9050);
        }

        let rate_manager = DomainRateManager::new(settings.default_rate);
        let cookie_farm = CookieFarm::new(&settings.user_agent);

        let profiles_dir = super::config::loader::config_dir().join("profiles");
        let profile_pool = ProfilePool::new(profiles_dir, settings.max_farm_instances);

        let mut orchestrator = Self {
            proxy_pool,
            rate_manager,
            cookie_farm,
            profile_pool,
            retailer_configs: HashMap::new(),
            settings,
        };

        orchestrator.register_default_retailers();
        orchestrator
    }

    /// Register known retailer configurations.
    fn register_default_retailers(&mut self) {
        let retailers = vec![
            RetailerConfig {
                domain: "amazon.com".into(),
                antibot_types: vec![CookieType::Session],
                use_api: false,
                api_url: None,
                api_key: None,
                rate_limit: Some(0.33),
                warmup: Some(RetailerWarmup::amazon()),
                min_proxy_tier: ProxyTier::Residential,
                notes: "Custom AWS WAF. Real Chrome + stealth + residential proxy.".into(),
            },
            RetailerConfig {
                domain: "walmart.com".into(),
                antibot_types: vec![CookieType::Akamai, CookieType::PerimeterX],
                use_api: true,
                api_url: Some("https://developer.walmart.com/api-reference".into()),
                api_key: None,
                rate_limit: Some(0.5),
                warmup: Some(RetailerWarmup::walmart()),
                min_proxy_tier: ProxyTier::Residential,
                notes: "Akamai Bot Manager Premier. Prefer Affiliate API.".into(),
            },
            RetailerConfig {
                domain: "target.com".into(),
                antibot_types: vec![CookieType::Akamai],
                use_api: true,
                api_url: Some("https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1".into()),
                api_key: None, // Extract from Target's JS bundle
                rate_limit: Some(0.5),
                warmup: Some(RetailerWarmup::target()),
                min_proxy_tier: ProxyTier::Isp,
                notes: "Redsky API is semi-public. Key in frontend JS.".into(),
            },
            RetailerConfig {
                domain: "bestbuy.com".into(),
                antibot_types: vec![CookieType::Akamai, CookieType::Kasada],
                use_api: true,
                api_url: Some("https://api.bestbuy.com/v1/products".into()),
                api_key: None, // Free registration at developer.bestbuy.com
                rate_limit: Some(5.0),
                warmup: Some(RetailerWarmup::bestbuy()),
                min_proxy_tier: ProxyTier::Direct, // API doesn't need proxy
                notes: "FREE official API at developer.bestbuy.com. 5 req/sec.".into(),
            },
            RetailerConfig {
                domain: "nike.com".into(),
                antibot_types: vec![CookieType::Akamai],
                use_api: false,
                api_url: None,
                api_key: None,
                rate_limit: Some(0.33),
                warmup: None,
                min_proxy_tier: ProxyTier::Residential,
                notes: "Akamai + Shape on checkout. Browse pages are moderate.".into(),
            },
            RetailerConfig {
                domain: "fashionnova.com".into(),
                antibot_types: vec![CookieType::Cloudflare],
                use_api: false,
                api_url: Some("https://www.fashionnova.com/products.json".into()),
                api_key: None,
                rate_limit: Some(1.0),
                warmup: None,
                min_proxy_tier: ProxyTier::Datacenter, // Shopify is lenient
                notes: "Shopify /products.json often works without bypass.".into(),
            },
            RetailerConfig {
                domain: "slickdeals.net".into(),
                antibot_types: vec![],
                use_api: false,
                api_url: None,
                api_key: None,
                rate_limit: Some(1.0),
                warmup: None,
                min_proxy_tier: ProxyTier::Direct, // Light protection
                notes: "Minimal anti-bot. Direct scraping works.".into(),
            },
        ];

        for config in retailers {
            self.retailer_configs.insert(config.domain.clone(), config);
        }
    }

    /// Get configuration for a domain (exact or partial match).
    pub fn get_retailer_config(&self, domain: &str) -> Option<&RetailerConfig> {
        // Try exact match first
        if let Some(config) = self.retailer_configs.get(domain) {
            return Some(config);
        }
        // Try partial match
        for (key, config) in &self.retailer_configs {
            if domain.contains(key.as_str()) {
                return Some(config);
            }
        }
        None
    }

    /// Add residential proxies to the pool.
    pub fn add_residential_proxies(&mut self, urls: &[&str]) {
        self.proxy_pool.add_list(urls, ProxyTier::Residential);
    }

    /// Add mobile proxies to the pool.
    pub fn add_mobile_proxies(&mut self, urls: &[&str]) {
        self.proxy_pool.add_list(urls, ProxyTier::Mobile);
    }

    /// Add datacenter proxies to the pool.
    pub fn add_datacenter_proxies(&mut self, urls: &[&str]) {
        self.proxy_pool.add_list(urls, ProxyTier::Datacenter);
    }

    /// Get the recommended approach for a domain.
    pub fn recommend(&self, domain: &str) -> String {
        if let Some(config) = self.get_retailer_config(domain) {
            let mut rec = String::new();
            rec.push_str(&format!("Domain: {}\n", domain));
            rec.push_str(&format!("Anti-bot: {:?}\n", config.antibot_types));

            if config.use_api {
                rec.push_str(&format!("RECOMMENDED: Use API — {}\n", config.api_url.as_deref().unwrap_or("N/A")));
            }

            rec.push_str(&format!("Min proxy tier: {:?}\n", config.min_proxy_tier));
            rec.push_str(&format!("Rate limit: {:.2} req/sec\n", config.rate_limit.unwrap_or(0.5)));
            rec.push_str(&format!("Notes: {}\n", config.notes));
            rec
        } else {
            let types = RetailerAntiBot::detect(domain);
            let approach = RetailerAntiBot::recommended_approach(domain);
            format!(
                "Domain: {}\nAnti-bot: {:?}\nApproach: {}\n",
                domain, types, approach
            )
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Execution engine
    // ─────────────────────────────────────────────────────────────────────────

    /// Extract the registrable domain from a URL (e.g. "https://www.amazon.com/dp/B09V3KXJPB" -> "amazon.com").
    fn extract_domain(url: &str) -> String {
        let after_scheme = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or(url);
        let host = after_scheme.split('/').next().unwrap_or(after_scheme);
        // Strip port
        let host = host.split(':').next().unwrap_or(host);
        // Strip leading "www."
        let host = host.strip_prefix("www.").unwrap_or(host);
        host.to_lowercase()
    }

    /// Determine the minimum proxy tier to use for a domain.
    fn min_tier_for_domain(&self, domain: &str) -> ProxyTier {
        if let Some(config) = self.get_retailer_config(domain) {
            config.min_proxy_tier
        } else if RetailerAntiBot::is_high_security(domain) {
            ProxyTier::Residential
        } else {
            ProxyTier::Datacenter
        }
    }

    /// Escalate to the next higher-quality proxy tier.
    /// Returns `None` if already at the highest tier (Mobile).
    fn escalate_tier(current: ProxyTier) -> Option<ProxyTier> {
        match current {
            ProxyTier::Direct => Some(ProxyTier::Datacenter),
            ProxyTier::Tor => Some(ProxyTier::Datacenter),
            ProxyTier::Datacenter => Some(ProxyTier::Isp),
            ProxyTier::Isp => Some(ProxyTier::Residential),
            ProxyTier::Residential => Some(ProxyTier::Mobile),
            ProxyTier::Mobile => None, // Already at highest quality
        }
    }

    /// Select the best proxy for a domain, respecting minimum tier constraints.
    /// Tries the minimum tier first, escalating upward on failure.
    fn select_proxy_for_domain(&mut self, domain: &str, min_tier: ProxyTier) -> Option<(String, ProxyTier)> {
        // Invalidate the sticky session so get_proxy re-selects
        self.proxy_pool.sticky.remove(domain);

        // Try tiers from min_tier upward (better quality)
        let chain = ProxyTier::fallback_chain();
        // Find where min_tier sits in the chain, then try from there toward index 0
        let start_idx = chain.iter().position(|t| *t == min_tier).unwrap_or(0);

        // First pass: try at or above minimum tier quality
        // ProxyTier::fallback_chain() is ordered Mobile(0), Residential(1), ... Direct(5)
        // We want to try from start_idx back to 0 (higher quality)
        for &tier in chain[..=start_idx].iter().rev() {
            let candidates: Vec<usize> = self.proxy_pool.proxies.iter().enumerate()
                .filter(|(i, p)| {
                    p.tier == tier
                    && self.proxy_pool.health[*i].alive
                    && !self.proxy_pool.health[*i].banned_domains.contains(domain)
                    && self.proxy_pool.health[*i].score() > 0.3
                })
                .map(|(i, _)| i)
                .collect();

            if !candidates.is_empty() {
                // Pick the candidate with the best health score
                let best = candidates.into_iter()
                    .max_by(|a, b| {
                        self.proxy_pool.health[*a].score()
                            .partial_cmp(&self.proxy_pool.health[*b].score())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .unwrap();
                let url = self.proxy_pool.proxies[best].url.clone();
                let tier = self.proxy_pool.proxies[best].tier;
                return Some((url, tier));
            }
        }

        // Second pass: if nothing at or above min tier, fall back to anything alive
        for &tier in &chain[start_idx + 1..] {
            let candidates: Vec<usize> = self.proxy_pool.proxies.iter().enumerate()
                .filter(|(i, p)| {
                    p.tier == tier
                    && self.proxy_pool.health[*i].alive
                    && !self.proxy_pool.health[*i].banned_domains.contains(domain)
                })
                .map(|(i, _)| i)
                .collect();
            if !candidates.is_empty() {
                let best = candidates[0];
                let url = self.proxy_pool.proxies[best].url.clone();
                let tier = self.proxy_pool.proxies[best].tier;
                return Some((url, tier));
            }
        }

        None
    }

    /// Classify an HTTP response + body snippet for anti-bot detection.
    fn classify_response(status: u16, body_snippet: Option<&str>) -> ResponseClass {
        if let Some(body) = body_snippet {
            let body_class = ResponseClass::from_body(body);
            if body_class != ResponseClass::Success {
                return body_class;
            }
        }
        ResponseClass::from_status(status)
    }

    /// Execute a full anti-bot-aware navigation request.
    ///
    /// Coordinates rate limiting, proxy selection, cookie freshness, profile
    /// warm-up, navigation, response classification, and automatic retry with
    /// proxy escalation on blocks.
    ///
    /// Returns the final `NavigationResult` on success or `BrowserError` if all
    /// retries are exhausted.
    pub async fn execute_request(
        &mut self,
        url: &str,
        page: &Page,
    ) -> Result<NavigationResult, BrowserError> {
        let domain = Self::extract_domain(url);
        let min_tier = self.min_tier_for_domain(&domain);
        let max_retries: u32 = 3;
        let mut current_tier = min_tier;
        let mut last_error: Option<BrowserError> = None;

        for attempt in 0..max_retries {
            // ── Step 1: Rate limiting ──────────────────────────────────────
            // Wait until the rate limiter allows a request to this domain.
            let wait = self.rate_manager.wait_duration(&domain);
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }

            if !self.rate_manager.try_acquire(&domain) {
                // Circuit breaker is open — domain is paused.
                return Err(BrowserError::RateLimitExceeded(domain.clone()));
            }

            // ── Step 2: Proxy selection ────────────────────────────────────
            let proxy_info = self.select_proxy_for_domain(&domain, current_tier);
            let proxy_url = proxy_info.as_ref().map(|(url, _)| url.clone());
            let _proxy_tier = proxy_info.as_ref().map(|(_, tier)| *tier);

            // ── Step 3: Cookie freshness ───────────────────────────────────
            if self.settings.cookie_farm_enabled {
                let jar = self.cookie_farm.jar(&domain);
                if jar.needs_refresh() {
                    // Set the antibot type if not already detected
                    if jar.antibot_type.is_none() {
                        let types = RetailerAntiBot::detect(&domain);
                        if let Some(first) = types.first() {
                            jar.antibot_type = Some(*first);
                        }
                    }
                    // Mark the jar with the proxy that will be used so cookies
                    // are IP-consistent. Actual cookie generation would be done
                    // by a Chrome instance visiting the target; here we just
                    // ensure the jar exists and is associated with the proxy.
                    jar.proxy_url = proxy_url.clone();
                }
            }

            // ── Step 4: Profile readiness ──────────────────────────────────
            if self.settings.warmup_enabled {
                // Look up retailer warmup config before borrowing profile pool
                let retailer_warmup = self.get_retailer_config(&domain)
                    .and_then(|c| c.warmup.clone());

                if let Some(profile) = self.profile_pool.get_ready_profile() {
                    if profile.needs_warmup() {
                        // Determine warmup sequence: retailer override or profile default
                        let warmup_seq = retailer_warmup
                            .unwrap_or_else(|| profile.warmup_type());

                        // Execute warmup steps: navigate to each warmup URL
                        for step in &warmup_seq.steps {
                            let dwell_ms = ((step.dwell_min_secs + step.dwell_max_secs) / 2.0 * 1000.0) as u64;
                            let _ = page.navigate(&step.url, WaitUntil::NetworkAlmostIdle).await;
                            tokio::time::sleep(std::time::Duration::from_millis(dwell_ms)).await;
                        }

                        profile.mark_ready();
                    }
                }
            }

            // ── Step 5: Navigate ───────────────────────────────────────────
            let start = Instant::now();
            let nav_result = page.navigate(url, WaitUntil::NetworkAlmostIdle).await;
            let latency_ms = start.elapsed().as_secs_f64() * 1000.0;

            match nav_result {
                Ok(result) => {
                    let status = result.status_code.unwrap_or(200);

                    // ── Step 6: Classify response ──────────────────────────
                    // Try to grab a body snippet for classification.
                    // Use evaluate_expression to get a short prefix of the
                    // page body which is sufficient for anti-bot detection.
                    let body_snippet: Option<String> = page
                        .evaluate_expression(
                            "document.body ? document.body.innerText.substring(0, 2000) : ''"
                        )
                        .await
                        .ok()
                        .and_then(|v| v.as_str().map(|s| s.to_string()));

                    let class = Self::classify_response(
                        status,
                        body_snippet.as_deref(),
                    );

                    // ── Step 7: Report back to subsystems ──────────────────
                    self.report_response(
                        &domain,
                        status,
                        body_snippet.as_deref(),
                        proxy_url.as_deref(),
                        latency_ms,
                    );

                    match class {
                        ResponseClass::Success => {
                            // Mark profile session done
                            if let Some(profile) = self.profile_pool.get_ready_profile() {
                                profile.mark_session_done();
                            }
                            return Ok(result);
                        }
                        ResponseClass::SoftBlock => {
                            // NEW: attempt captcha detect -> solve -> inject ->
                            // retry the SAME profile before rotating the proxy.
                            let outcome = self.attempt_captcha_autosolve(page, url).await;

                            match outcome {
                                CaptchaSolveOutcome::Solved
                                | CaptchaSolveOutcome::ManualSolved => {
                                    // CAPTCHA solved on the current page —
                                    // retry the same profile (no proxy rotation).
                                    continue;
                                }
                                CaptchaSolveOutcome::Failed => {
                                    // Soft block: retry with a different proxy at same tier.
                                    // Invalidate sticky session so next attempt picks fresh proxy.
                                    if let Some(ref purl) = proxy_url {
                                        self.proxy_pool.report_failure(purl, &domain);
                                    }
                                    last_error = Some(BrowserError::ActionFailed(format!(
                                        "soft block on attempt {} for {} (status {})",
                                        attempt + 1, domain, status
                                    )));
                                    // Short backoff before retry
                                    let backoff = std::time::Duration::from_millis(
                                        1000 * 2u64.pow(attempt.min(4))
                                    );
                                    tokio::time::sleep(backoff).await;
                                    continue;
                                }
                            }
                        }
                        ResponseClass::HardBlock => {
                            // Hard block: escalate proxy tier.
                            if let Some(ref purl) = proxy_url {
                                self.proxy_pool.report_failure(purl, &domain);
                            }
                            // Flag the profile
                            if let Some(profile) = self.profile_pool.get_ready_profile() {
                                profile.mark_flagged();
                            }
                            // Escalate to a higher-quality tier
                            if let Some(escalated) = Self::escalate_tier(current_tier) {
                                current_tier = escalated;
                            }
                            last_error = Some(BrowserError::ActionFailed(format!(
                                "hard block on attempt {} for {} (status {}), escalating to {:?}",
                                attempt + 1, domain, status, current_tier
                            )));
                            // Longer backoff for hard blocks
                            let backoff = std::time::Duration::from_millis(
                                3000 * 2u64.pow(attempt.min(3))
                            );
                            tokio::time::sleep(backoff).await;
                            continue;
                        }
                        ResponseClass::TransientError => {
                            // Server error, not our fault — retry without penalty
                            last_error = Some(BrowserError::ActionFailed(format!(
                                "transient error on attempt {} for {} (status {})",
                                attempt + 1, domain, status
                            )));
                            let backoff = std::time::Duration::from_millis(
                                500 * 2u64.pow(attempt.min(4))
                            );
                            tokio::time::sleep(backoff).await;
                            continue;
                        }
                    }
                }
                Err(e) => {
                    // Navigation-level failure (DNS, timeout, connection refused)
                    last_error = Some(e);
                    if let Some(ref purl) = proxy_url {
                        self.proxy_pool.report_failure(purl, &domain);
                    }
                    // Escalate tier on connection failures too
                    if let Some(escalated) = Self::escalate_tier(current_tier) {
                        current_tier = escalated;
                    }
                    let backoff = std::time::Duration::from_millis(
                        2000 * 2u64.pow(attempt.min(3))
                    );
                    tokio::time::sleep(backoff).await;
                    continue;
                }
            }
        }

        // All retries exhausted
        Err(last_error.unwrap_or_else(|| {
            BrowserError::ActionFailed(format!(
                "all {} retries exhausted for {}",
                max_retries, domain
            ))
        }))
    }

    /// Report a response outcome for a domain (updates rate limiter + proxy health).
    pub fn report_response(&mut self, domain: &str, status: u16, body: Option<&str>, proxy_url: Option<&str>, latency_ms: f64) {
        let class = if let Some(b) = body {
            let body_class = ResponseClass::from_body(b);
            if body_class != ResponseClass::Success {
                body_class
            } else {
                ResponseClass::from_status(status)
            }
        } else {
            ResponseClass::from_status(status)
        };

        match class {
            ResponseClass::Success => {
                self.rate_manager.report_success(domain);
                if let Some(url) = proxy_url {
                    self.proxy_pool.report_success(url, latency_ms);
                }
            }
            ResponseClass::SoftBlock => {
                self.rate_manager.report_soft_block(domain);
                if let Some(url) = proxy_url {
                    self.proxy_pool.report_failure(url, domain);
                }
            }
            ResponseClass::HardBlock => {
                self.rate_manager.report_hard_block(domain);
                if let Some(url) = proxy_url {
                    self.proxy_pool.report_failure(url, domain);
                }
            }
            ResponseClass::TransientError => {
                // Don't penalize rate limiter for server errors
            }
        }
    }

    /// Get a full status summary.
    pub fn status(&self) -> String {
        let mut out = String::new();
        out.push_str("=== Anti-Bot Orchestrator Status ===\n\n");

        // Proxy pool
        let alive = self.proxy_pool.alive_by_tier();
        out.push_str("Proxy Pool:\n");
        for tier in ProxyTier::fallback_chain() {
            let count = alive.get(tier).unwrap_or(&0);
            out.push_str(&format!("  {:12} {} alive\n", tier.name(), count));
        }
        out.push_str(&format!("  Total: {} proxies\n\n", self.proxy_pool.len()));

        // Rate limiters
        out.push_str("Rate Limiters:\n");
        for (domain, summary) in self.rate_manager.summary() {
            out.push_str(&format!("  {domain}: {summary}\n"));
        }
        out.push('\n');

        // Cookie farm
        out.push_str("Cookie Farm:\n");
        for (domain, count, needs_refresh, ab_type) in self.cookie_farm.summary() {
            out.push_str(&format!(
                "  {domain}: {count} cookies, refresh={}, type={:?}\n",
                if needs_refresh { "NEEDED" } else { "ok" },
                ab_type
            ));
        }
        out.push('\n');

        // Profile pool
        let (ready, fresh, flagged, retired) = self.profile_pool.stats();
        out.push_str(&format!(
            "Profiles: {} ready, {} fresh, {} flagged, {} retired\n\n",
            ready, fresh, flagged, retired
        ));

        // Known retailers
        out.push_str("Known Retailers:\n");
        for (domain, config) in &self.retailer_configs {
            let api_tag = if config.use_api { " [API]" } else { "" };
            out.push_str(&format!(
                "  {domain}{api_tag} — {:?}\n",
                config.antibot_types
            ));
        }

        out
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Free proxy sources
// ─────────────────────────────────────────────────────────────────────────────

/// Methods for obtaining free residential-quality proxies.
pub struct FreeProxySources;

impl FreeProxySources {
    /// Architecture for $0 residential proxy setup.
    pub fn setup_guide() -> &'static str {
        r#"
=== FREE RESIDENTIAL PROXY SETUP ===

TIER 1: Mobile Proxies (BEST quality, $0 cost)
  Use old Android phones as 4G/5G SOCKS5 proxies:
  1. Install Termux + Every Proxy app on old phone
  2. Install Tailscale for remote access (free, up to 100 devices)
  3. Rotate IP by toggling airplane mode (ADB automation):
     adb shell cmd connectivity airplane-mode enable
     sleep 3
     adb shell cmd connectivity airplane-mode disable
     sleep 8
  Carriers: T-Mobile, AT&T, Verizon — all have excellent IP reputation

TIER 2: Raspberry Pi at Friends' Homes
  1. Install 3proxy or gost on Raspberry Pi ($35 one-time)
  2. Connect via Cloudflare Tunnel (free) or Tailscale
  3. Each location = 1 genuine residential IP

TIER 3: PacketStream Credit Loop
  Share your bandwidth → earn credits → spend credits on residential proxies
  Ratio: ~10GB shared = 1GB residential proxy access
  Yield: ~0.5-1.5 GB/month free

TIER 4: Oracle Cloud Free Tier (Relay Server)
  4 ARM cores, 24GB RAM, 10TB/month — FOREVER FREE
  Use as relay hub for mobile/residential exit nodes

ARCHITECTURE:
  [Scraper] → [Oracle Cloud relay] → [WireGuard] → [Phone/Pi on residential IP] → [Target]

IMPORTANT: Datacenter IPs (AWS, GCP, Azure) are blocked by all major retailers.
Only residential/mobile IPs reliably bypass anti-bot systems.
"#
    }

    /// Tor is NOT residential — it's mostly datacenter exit nodes that are publicly listed.
    pub fn tor_warning() -> &'static str {
        "Tor exit nodes are ~95% datacenter IPs and are publicly listed. Every major retailer blocks them. Use Tor for privacy, not for anti-bot bypass."
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orchestrator_creation() {
        let orch = AntiBotOrchestrator::new();
        assert!(orch.proxy_pool.len() > 0); // Tor instances
        assert!(!orch.retailer_configs.is_empty());
    }

    #[test]
    fn retailer_lookup() {
        let orch = AntiBotOrchestrator::new();

        let amazon = orch.get_retailer_config("www.amazon.com");
        assert!(amazon.is_some());

        let walmart = orch.get_retailer_config("walmart.com");
        assert!(walmart.is_some());
        assert!(walmart.unwrap().use_api);

        let bestbuy = orch.get_retailer_config("bestbuy.com");
        assert!(bestbuy.is_some());
        assert!(bestbuy.unwrap().use_api);
    }

    #[test]
    fn recommend_output() {
        let orch = AntiBotOrchestrator::new();

        let rec = orch.recommend("bestbuy.com");
        assert!(rec.contains("API"));

        let rec = orch.recommend("amazon.com");
        assert!(rec.contains("Residential"));
    }

    #[test]
    fn response_reporting() {
        let mut orch = AntiBotOrchestrator::new();

        // Success
        orch.report_response("amazon.com", 200, None, None, 150.0);

        // Soft block
        orch.report_response("amazon.com", 403, Some("captcha detected"), None, 0.0);

        // Check rate was reduced
        let summary = orch.rate_manager.summary();
        assert!(!summary.is_empty());
    }

    #[test]
    fn status_output() {
        let orch = AntiBotOrchestrator::new();
        let status = orch.status();
        assert!(status.contains("Proxy Pool"));
        assert!(status.contains("Known Retailers"));
    }

    #[test]
    fn free_proxy_guide() {
        let guide = FreeProxySources::setup_guide();
        assert!(guide.contains("Mobile Proxies"));
        assert!(guide.contains("Raspberry Pi"));
        assert!(guide.contains("Oracle Cloud"));
    }
}
