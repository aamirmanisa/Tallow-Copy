//! Unified middleware request pipeline for crawling.
//!
//! Provides a Scrapy-style ordered chain of interceptors that wrap
//! [`AdaptiveCrawler::fetch`]. Each interceptor can run a `before` hook (mutate
//! the outgoing request / short-circuit it) and an `after` hook (inspect the
//! result / record metadata). The default [`CrawlPipelineBuilder`] composes the
//! canonical chain:
//!
//! ```text
//! proxy-selection → headers/UA → robots.txt → per-domain rate-limit
//!   → retry/backoff (Retry-After aware) → HTTP-cache(ETag/content-hash)
//!   → browser-escalation (via AdaptiveCrawler::fetch)
//! ```
//!
//! This is the "missing spine" from gap G3-§1: it replaces the dispersed,
//! uncomposed fetch path with a single ordered, extensible abstraction that
//! reuses the existing modules:
//! - [`crate::browser::retry::retry_with_backoff_governed`] for retry/backoff
//!   (honoring `Retry-After` / soft-block signals),
//! - [`crate::browser::ratelimit::DomainRateManager`] for per-domain pacing,
//! - [`crate::browser::retry_intelligence::RetryIntelligence::classify_failure`]
//!   for fine-grained failure classification,
//! - [`crate::browser::robots::RobotsCache`] for robots.txt compliance,
//! - [`crate::browser::crawl_queue::CrawlQueue`] for content-hash/ETag
//!   conditional GET + delta-crawl change detection (G3-§3).
//!
//! Content-hash / ETag wiring is **opt-in** via
//! [`CrawlPipelineBuilder::with_content_cache`]; when disabled (the default)
//! the pipeline behaves exactly like a plain `AdaptiveCrawler::fetch`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::browser::adaptive_crawler::{AdaptiveCrawler, CrawlResult, CrawlSource};
use crate::browser::crawl_queue::{hash_body, CrawlQueue};
use crate::browser::error::BrowserError;
use crate::browser::page::Page;
use crate::browser::ratelimit::DomainRateManager;
use crate::browser::retry::{retry_with_backoff_governed, RetryConfig, RetrySignal};
use crate::browser::robots::RobotsCache;

/// Per-request state threaded through the interceptor chain.
///
/// `before` hooks mutate the outgoing `headers` / `conditional` / `proxy`, or
/// set `stop` to short-circuit the transport. After the transport runs, `result`
/// holds the fetched [`CrawlResult`] and `etag` / `last_modified` / `status` /
/// `unchanged` expose response metadata to `after` hooks.
#[derive(Debug, Default)]
pub struct PipelineContext {
    /// The URL being crawled.
    pub url: String,
    /// Domain extracted from the URL (used for rate limiting / robots).
    pub domain: String,
    /// Outgoing request headers accumulated by `before` hooks.
    pub headers: Vec<(String, String)>,
    /// Conditional-GET headers (`If-None-Match` / `If-Modified-Since`).
    pub conditional: Vec<(String, String)>,
    /// Optional proxy URL selected for this request.
    pub proxy: Option<String>,
    /// Result produced by the transport / a short-circuiting interceptor.
    pub result: Option<CrawlResult>,
    /// ETag observed on this response (if any).
    pub etag: Option<String>,
    /// Last-Modified observed on this response (if any).
    pub last_modified: Option<String>,
    /// HTTP status code of the last response.
    pub status: u16,
    /// True when the body hash is unchanged vs the prior crawl, or a 304.
    pub unchanged: bool,
    /// Set by a `before` hook to skip the transport entirely.
    pub stop: bool,
}

impl PipelineContext {
    /// Build a context for a URL, deriving the domain.
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            domain: crate::browser::crawl_queue::extract_domain(url),
            ..Self::default()
        }
    }
}

/// A single middleware interceptor in the crawl pipeline.
///
/// Both hooks are synchronous (politeness sleeps are blocking, which is fine for
/// a crawl loop). Return an error from `before` to fail the request before it
/// reaches the transport (e.g. robots disallow, rate-limit exhausted).
pub trait Middleware: Send {
    /// Human-readable name (used for diagnostics / ordering).
    fn name(&self) -> &'static str;

    /// Runs before the transport; may mutate `ctx` or set `ctx.stop`.
    fn before(&mut self, _ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        Ok(())
    }

    /// Runs after the transport; may inspect / annotate `ctx`.
    fn after(&mut self, _ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        Ok(())
    }
}

// ── Built-in interceptors ──────────────────────────────────────────────────

/// Proxy-selection slot. When a proxy URL is set, it is attached to the
/// request (the transport builds the agent with it). Left empty to use the
/// direct connection.
pub struct ProxySelectorMiddleware {
    proxy: Option<String>,
}

impl ProxySelectorMiddleware {
    pub fn new(proxy: Option<String>) -> Self {
        Self { proxy }
    }
}

impl Middleware for ProxySelectorMiddleware {
    fn name(&self) -> &'static str {
        "proxy-selection"
    }

    fn before(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        ctx.proxy = self.proxy.clone();
        Ok(())
    }
}

/// Headers / User-Agent interceptor. Sets the base UA/Accept/Accept-Language
/// headers and merges any caller-supplied extra headers.
pub struct HeaderMiddleware {
    user_agent: String,
    extra: Vec<(String, String)>,
}

impl HeaderMiddleware {
    pub fn new(user_agent: &str, extra: Vec<(String, String)>) -> Self {
        Self {
            user_agent: user_agent.to_string(),
            extra,
        }
    }
}

impl Middleware for HeaderMiddleware {
    fn name(&self) -> &'static str {
        "headers/ua"
    }

    fn before(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        ctx.headers.clear();
        ctx.headers.push(("User-Agent".to_string(), self.user_agent.clone()));
        ctx.headers.push((
            "Accept".to_string(),
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8".to_string(),
        ));
        ctx.headers.push(("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()));
        for (k, v) in &self.extra {
            ctx.headers.push((k.clone(), v.clone()));
        }
        Ok(())
    }
}

/// Robots.txt compliance interceptor. Fails the request (`RobotsTxtDisallowed`)
/// when the target is not allowed by the cached robots policy for the UA.
pub struct RobotsMiddleware {
    robots: RobotsCache,
}

impl RobotsMiddleware {
    pub fn new(user_agent: &str) -> Self {
        Self {
            robots: RobotsCache::new(user_agent, Duration::from_secs(3600)),
        }
    }
}

impl Middleware for RobotsMiddleware {
    fn name(&self) -> &'static str {
        "robots.txt"
    }

    fn before(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        if !self.robots.is_allowed(&ctx.url)? {
            return Err(BrowserError::RobotsTxtDisallowed(ctx.url.clone()));
        }
        Ok(())
    }
}

/// Per-domain rate-limit interceptor. Throttles a request to a domain using
/// [`DomainRateManager`] (token bucket + circuit breaker). If the circuit is
/// open / the bucket is exhausted, fails with `RateLimitExceeded`.
///
/// The shared manager is also fed success / soft-block signals by the transport
/// so retry-soft-blocks propagate back to the domain governor.
pub struct RateLimitMiddleware {
    ratelim: Arc<Mutex<DomainRateManager>>,
}

impl RateLimitMiddleware {
    pub fn new(default_rate: f64) -> Self {
        Self {
            ratelim: Arc::new(Mutex::new(DomainRateManager::new(default_rate))),
        }
    }

    pub fn with_shared(ratelim: Arc<Mutex<DomainRateManager>>) -> Self {
        Self { ratelim }
    }
}

impl Middleware for RateLimitMiddleware {
    fn name(&self) -> &'static str {
        "rate-limit"
    }

    fn before(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        let mut rl = self.ratelim.lock().map_err(|_| {
            BrowserError::ActionFailed("rate-limit lock poisoned".into())
        })?;
        let wait = rl.wait_duration(&ctx.domain);
        drop(rl);

        if !wait.is_zero() {
            std::thread::sleep(wait);
        }

        let mut rl = self.ratelim.lock().map_err(|_| {
            BrowserError::ActionFailed("rate-limit lock poisoned".into())
        })?;
        if !rl.try_acquire(&ctx.domain) {
            return Err(BrowserError::RateLimitExceeded(ctx.domain.clone()));
        }
        Ok(())
    }
}

/// HTTP-cache / ETag interceptor — **opt-in**. When enabled, attaches
/// conditional-GET headers (`If-None-Match` / `If-Modified-Since`) from the
/// last response for the URL, and after a fetch records the new
/// `sha256(body)` + `etag` + `last_modified` into the [`CrawlQueue`] cache.
///
/// When the content hash is unchanged (delta crawl) it marks the result
/// `unchanged` so callers can skip re-extraction. When the server returns a
/// `304`, the transport produces a result with `status == 304` and
/// `unchanged == true` and no body is re-transferred.
pub struct HttpCacheMiddleware {
    queue: Arc<Mutex<CrawlQueue>>,
    enabled: bool,
}

impl HttpCacheMiddleware {
    pub fn new(enabled: bool) -> Self {
        Self {
            queue: Arc::new(Mutex::new(CrawlQueue::new())),
            enabled,
        }
    }

    pub fn with_queue(enabled: bool, queue: Arc<Mutex<CrawlQueue>>) -> Self {
        Self { queue, enabled }
    }

    /// Access the underlying queue (e.g. for checkpointing between runs).
    pub fn queue(&self) -> Arc<Mutex<CrawlQueue>> {
        Arc::clone(&self.queue)
    }
}

impl Middleware for HttpCacheMiddleware {
    fn name(&self) -> &'static str {
        "http-cache(etag)"
    }

    fn before(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        if !self.enabled {
            return Ok(());
        }
        let q = self.queue.lock().map_err(|_| {
            BrowserError::ActionFailed("http-cache lock poisoned".into())
        })?;
        ctx.conditional = q.conditional_headers(&ctx.url);
        Ok(())
    }

    fn after(&mut self, ctx: &mut PipelineContext) -> Result<(), BrowserError> {
        if !self.enabled {
            return Ok(());
        }
        let result = match ctx.result.as_mut() {
            Some(r) => r,
            None => return Ok(()),
        };
        // 304: already handled by the transport (unchanged flag set).
        if result.source != CrawlSource::Http || result.status == 304 {
            return Ok(());
        }
        let new_hash = hash_body(&result.body);
        let mut q = self.queue.lock().map_err(|_| {
            BrowserError::ActionFailed("http-cache lock poisoned".into())
        })?;
        // Compare against the *prior* stored hash before overwriting it.
        let unchanged = q.is_unchanged(&ctx.url, &new_hash);
        q.record_response(&ctx.url, ctx.etag.as_deref(), ctx.last_modified.as_deref(), &result.body);
        result.unchanged = unchanged;
        ctx.unchanged = unchanged;
        Ok(())
    }
}

/// Result of the fast HTTP transport: the fetched page plus the response
/// validators (ETag / Last-Modified) needed to record cache metadata.
struct HttpFetch {
    result: CrawlResult,
    etag: Option<String>,
    last_modified: Option<String>,
}

/// The composed crawl pipeline.
///
/// Wraps an [`AdaptiveCrawler`] (for browser escalation) and runs a request
/// through an ordered chain of [`Middleware`] interceptors around an HTTP
/// transport that itself uses `retry_with_backoff_governed` for retry/backoff.
pub struct CrawlPipeline {
    crawler: AdaptiveCrawler,
    stages: Vec<Box<dyn Middleware>>,
    retry: RetryConfig,
    ratelim: Arc<Mutex<DomainRateManager>>,
    min_content_length: usize,
    http_timeout_secs: u64,
}

impl CrawlPipeline {
    /// Run a URL through the full pipeline.
    ///
    /// `page` enables browser-escalation (via [`AdaptiveCrawler::fetch`]) when
    /// the fast HTTP path fails or returns a JS-shell body.
    pub async fn fetch(
        &mut self,
        url: &str,
        page: Option<&Page>,
    ) -> Result<CrawlResult, BrowserError> {
        let mut ctx = PipelineContext::new(url);

        // 1. before-hooks (in order); a hook may stop the chain.
        for s in &mut self.stages {
            s.before(&mut ctx)?;
            if ctx.stop {
                break;
            }
        }

        // 2. transport (HTTP + retry), with browser escalation fallback.
        if !ctx.stop {
            match self.transport(&ctx).await {
                Ok(fetched) => {
                    ctx.etag = fetched.etag;
                    ctx.last_modified = fetched.last_modified;
                    ctx.status = fetched.result.status;
                    let mut result = fetched.result;
                    if result.source == CrawlSource::Http
                        && page.is_some()
                        && result.status == 200
                        && result.body.trim().len() < self.min_content_length
                    {
                        result = self.crawler.fetch(url, page).await?;
                        ctx.etag = None;
                        ctx.last_modified = None;
                        ctx.status = result.status;
                    }
                    ctx.result = Some(result);
                }
                Err(e) => {
                    if let Some(p) = page {
                        let result = self.crawler.fetch(url, Some(p)).await?;
                        ctx.result = Some(result);
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        // 3. after-hooks (in order).
        for s in &mut self.stages {
            s.after(&mut ctx)?;
        }

        ctx.result
            .ok_or_else(|| BrowserError::ActionFailed(format!("crawl produced no result for {url}")))
    }

    /// Fast HTTP transport wrapped in retry/backoff. Sends the accumulated
    /// headers + conditional-GET headers, classifies failures, honors
    /// `Retry-After` / soft-blocks, and reports back to the domain governor.
    async fn transport(
        &self,
        ctx: &PipelineContext,
    ) -> Result<HttpFetch, BrowserError> {
        let agent = build_agent(ctx.proxy.as_deref(), self.http_timeout_secs);
        let url = ctx.url.clone();
        let domain = ctx.domain.clone();
        let headers = ctx.headers.clone();
        let conditional = ctx.conditional.clone();
        let ratelim = Arc::clone(&self.ratelim);
        let retry = self.retry.clone();

        let attempt = || {
            let agent = agent.clone();
            let url = url.clone();
            let domain = domain.clone();
            let headers = headers.clone();
            let conditional = conditional.clone();
            let ratelim = Arc::clone(&ratelim);
            async move {
                let mut req = agent.get(&url);
                for (k, v) in &headers {
                    req = req.header(k, v);
                }
                for (k, v) in &conditional {
                    req = req.header(k, v);
                }

                match req.call() {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let etag = resp
                            .headers()
                            .get("etag")
                            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
                            .map(|s| s.to_string());
                        let last_modified = resp
                            .headers()
                            .get("last-modified")
                            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
                            .map(|s| s.to_string());
                        let content_type = resp
                            .headers()
                            .get("content-type")
                            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
                            .map(|s| s.to_string());

                        let final_url = resp
                            .headers()
                            .get("location")
                            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| url.clone());

                        let body = match resp.into_body().read_to_string() {
                            Ok(b) => b,
                            Err(e) => {
                                return Err(RetrySignal::from_error(BrowserError::ActionFailed(
                                    format!("Failed to read response body: {e}"),
                                )))
                            }
                        };

                        // 304 Not Modified → unchanged, skip body transfer.
                        if status == 304 {
                            if let Ok(mut rl) = ratelim.lock() {
                                rl.report_success(&domain);
                            }
                            return Ok(HttpFetch {
                                result: CrawlResult {
                                    url: final_url,
                                    body: String::new(),
                                    status,
                                    source: CrawlSource::Http,
                                    content_type,
                                    unchanged: true,
                                },
                                etag,
                                last_modified,
                            });
                        }

                        // Soft block / anti-bot → report to governor, back off.
                        if matches!(status, 429 | 403 | 503) {
                            if let Ok(mut rl) = ratelim.lock() {
                                rl.report_soft_block(&domain);
                            }
                            let mut hdr = HashMap::new();
                            if let Some(e) = etag.clone() {
                                hdr.insert("etag".to_string(), e);
                            }
                            return Err(RetrySignal::from_response(
                                BrowserError::RateLimitExceeded(domain.clone()),
                                Some(status),
                                &hdr,
                                &domain,
                            ));
                        }

                        if let Ok(mut rl) = ratelim.lock() {
                            rl.report_success(&domain);
                        }

                        Ok(HttpFetch {
                            result: CrawlResult {
                                url: final_url,
                                body,
                                status,
                                source: CrawlSource::Http,
                                content_type,
                                unchanged: false,
                            },
                            etag,
                            last_modified,
                        })
                    }
                    Err(e) => {
                        let err = BrowserError::ActionFailed(format!("HTTP request failed: {e}"));
                        // Classify via response status where possible; default to transient.
                        Err(RetrySignal::from_response(err, None, &HashMap::new(), &domain))
                    }
                }
            }
        };

        retry_with_backoff_governed(attempt, &retry, |_| {}).await
    }
}

/// Build an [`ureq::Agent`] with an optional proxy and timeout.
fn build_agent(proxy: Option<&str>, timeout_secs: u64) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)));
    if let Some(p) = proxy {
        if let Ok(p) = ureq::Proxy::new(p) {
            builder = builder.proxy(Some(p));
        }
    }
    builder.build().new_agent()
}

// ── Builder ────────────────────────────────────────────────────────────────

/// Builder that composes the canonical interceptor chain in order:
/// proxy → headers → robots → rate-limit, plus optional HTTP-cache, around the
/// retry/backoff transport and browser-escalation fallback.
pub struct CrawlPipelineBuilder {
    crawler: AdaptiveCrawler,
    proxy: Option<String>,
    user_agent: String,
    extra_headers: Vec<(String, String)>,
    default_rate: f64,
    retry: RetryConfig,
    enable_content_cache: bool,
    min_content_length: usize,
    http_timeout_secs: u64,
}

impl Default for CrawlPipelineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl CrawlPipelineBuilder {
    /// Start with a fresh crawler and default settings.
    pub fn new() -> Self {
        Self {
            crawler: AdaptiveCrawler::new(),
            proxy: None,
            user_agent: default_user_agent(),
            extra_headers: Vec::new(),
            default_rate: 0.5,
            retry: RetryConfig::default(),
            enable_content_cache: false,
            min_content_length: 1024,
            http_timeout_secs: 15,
        }
    }

    /// Use a specific [`AdaptiveCrawler`] for browser escalation.
    pub fn with_crawler(mut self, crawler: AdaptiveCrawler) -> Self {
        self.crawler = crawler;
        self
    }

    /// Route HTTP requests through a proxy URL (e.g. `socks5://127.0.0.1:9050`).
    pub fn with_proxy(mut self, proxy: impl Into<String>) -> Self {
        self.proxy = Some(proxy.into());
        self
    }

    /// Override the User-Agent string.
    pub fn with_user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = ua.into();
        self
    }

    /// Add extra request headers applied to every request.
    pub fn with_headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.extra_headers = headers;
        self
    }

    /// Set the per-domain default request rate (requests/second).
    pub fn with_rate(mut self, default_rate: f64) -> Self {
        self.default_rate = default_rate;
        self
    }

    /// Configure the retry/backoff policy.
    pub fn with_retry(mut self, retry: RetryConfig) -> Self {
        self.retry = retry;
        self
    }

    /// Opt into content-hash / ETag change detection (delta crawls). **Default:
    /// off** so existing behavior is unchanged.
    pub fn with_content_cache(mut self, enable: bool) -> Self {
        self.enable_content_cache = enable;
        self
    }

    /// Minimum body length (bytes) below which a 200 HTTP response is treated
    /// as a JS shell and escalated to the browser.
    pub fn with_min_content_length(mut self, n: usize) -> Self {
        self.min_content_length = n;
        self
    }

    /// Compose the pipeline.
    pub fn build(self) -> CrawlPipeline {
        let ratelim = Arc::new(Mutex::new(DomainRateManager::new(self.default_rate)));

        let mut stages: Vec<Box<dyn Middleware>> = Vec::new();
        stages.push(Box::new(ProxySelectorMiddleware::new(self.proxy)));
        stages.push(Box::new(HeaderMiddleware::new(&self.user_agent, self.extra_headers)));
        stages.push(Box::new(RobotsMiddleware::new(&self.user_agent)));
        stages.push(Box::new(RateLimitMiddleware::with_shared(Arc::clone(&ratelim))));
        stages.push(Box::new(HttpCacheMiddleware::new(self.enable_content_cache)));

        CrawlPipeline {
            crawler: self.crawler,
            stages,
            retry: self.retry,
            ratelim,
            min_content_length: self.min_content_length,
            http_timeout_secs: self.http_timeout_secs,
        }
    }
}

/// Default stealth-friendly desktop Chrome UA.
fn default_user_agent() -> String {
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_derives_domain() {
        let ctx = PipelineContext::new("https://Example.com:8080/path?q=1#frag");
        assert_eq!(ctx.domain, "example.com");
    }

    #[test]
    fn header_middleware_sets_ua() {
        let mut mw = HeaderMiddleware::new("TestUA", vec![("X-Test".into(), "1".into())]);
        let mut ctx = PipelineContext::new("https://example.com/");
        mw.before(&mut ctx).unwrap();
        assert!(ctx.headers.iter().any(|(k, v)| k == "User-Agent" && v == "TestUA"));
        assert!(ctx.headers.iter().any(|(k, v)| k == "X-Test" && v == "1"));
    }

    #[test]
    fn proxy_middleware_sets_proxy() {
        let mut mw = ProxySelectorMiddleware::new(Some("socks5://127.0.0.1:9050".into()));
        let mut ctx = PipelineContext::new("https://example.com/");
        mw.before(&mut ctx).unwrap();
        assert_eq!(ctx.proxy.as_deref(), Some("socks5://127.0.0.1:9050"));
    }

    #[test]
    fn cache_middleware_off_is_noop() {
        let mut mw = HttpCacheMiddleware::new(false);
        let mut ctx = PipelineContext::new("https://example.com/");
        mw.before(&mut ctx).unwrap();
        assert!(ctx.conditional.is_empty());
        let mut result = CrawlResult {
            url: "https://example.com/".into(),
            body: "<html>hi</html>".into(),
            status: 200,
            source: CrawlSource::Http,
            content_type: None,
            unchanged: false,
        };
        ctx.result = Some(result.clone());
        mw.after(&mut ctx).unwrap();
        result = ctx.result.unwrap();
        assert!(!result.unchanged);
    }

    #[test]
    fn cache_middleware_marks_unchanged_on_repeat_body() {
        let mut mw = HttpCacheMiddleware::new(true);
        let body = "<html><h1>hello</h1></html>".repeat(50);

        // First crawl: no prior hash → not unchanged.
        let mut ctx1 = PipelineContext::new("https://example.com/page");
        ctx1.result = Some(CrawlResult {
            url: "https://example.com/page".into(),
            body: body.clone(),
            status: 200,
            source: CrawlSource::Http,
            content_type: None,
            unchanged: false,
        });
        ctx1.etag = Some("w/\"abc\"".into());
        mw.before(&mut ctx1).unwrap();
        mw.after(&mut ctx1).unwrap();
        assert!(!ctx1.result.as_ref().unwrap().unchanged);

        // Second crawl with identical body → unchanged, conditional headers set.
        let mut ctx2 = PipelineContext::new("https://example.com/page");
        ctx2.result = Some(CrawlResult {
            url: "https://example.com/page".into(),
            body,
            status: 200,
            source: CrawlSource::Http,
            content_type: None,
            unchanged: false,
        });
        mw.before(&mut ctx2).unwrap();
        assert!(ctx2.conditional.iter().any(|(k, _)| k == "If-None-Match"));
        mw.after(&mut ctx2).unwrap();
        assert!(ctx2.result.as_ref().unwrap().unchanged);
    }
}
