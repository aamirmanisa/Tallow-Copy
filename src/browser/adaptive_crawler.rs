//! Adaptive crawler that auto-decides between fast HTTP and browser rendering.
//!
//! Tries a lightweight HTTP fetch first (via ureq). If the response looks
//! JS-rendered (thin body, `<noscript>` markers, framework root divs), it
//! falls back to full browser rendering through the CDP-based Page API.

use super::error::BrowserError;
use super::page::{Page, WaitUntil};

/// Where the content was obtained from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrawlSource {
    /// Fast HTTP fetch — no browser involved.
    Http,
    /// Full browser rendering via CDP.
    Browser,
}

/// Result of a single crawl operation.
#[derive(Debug, Clone)]
pub struct CrawlResult {
    /// Final URL (after redirects).
    pub url: String,
    /// Response body as UTF-8 text.
    pub body: String,
    /// HTTP status code.
    pub status: u16,
    /// Whether the content came from HTTP or browser rendering.
    pub source: CrawlSource,
    /// Content-Type header value, if present.
    pub content_type: Option<String>,
    /// Whether this fetch produced content identical to a prior crawl
    /// (content-hash unchanged / `304 Not Modified`). When `true` the caller
    /// may skip re-extraction (delta / incremental crawl).
    pub unchanged: bool,
}

/// Adaptive crawler that tries fast HTTP first and falls back to browser
/// rendering when the page requires JavaScript.
pub struct AdaptiveCrawler {
    http_client: ureq::Agent,
    /// Minimum body length (in bytes) to consider HTTP response meaningful.
    min_content_length: usize,
    /// User-Agent header for HTTP requests.
    user_agent: String,
    /// Timeout for HTTP requests in seconds.
    http_timeout_secs: u64,
}

impl AdaptiveCrawler {
    /// Create a new adaptive crawler with default settings.
    pub fn new() -> Self {
        let http_client = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build()
            .new_agent();
        Self {
            http_client,
            min_content_length: 1024,
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string(),
            http_timeout_secs: 15,
        }
    }

    /// Create a crawler with custom settings.
    pub fn with_config(min_content_length: usize, user_agent: &str, http_timeout_secs: u64) -> Self {
        let http_client = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(http_timeout_secs)))
            .build()
            .new_agent();
        Self {
            http_client,
            min_content_length,
            user_agent: user_agent.to_string(),
            http_timeout_secs,
        }
    }

    /// Try fast HTTP first, fall back to browser if JS-rendered.
    ///
    /// If `page` is `None`, only HTTP is attempted. If the HTTP response
    /// looks like it needs JS rendering and a `Page` is available, the
    /// browser will be used as a fallback.
    pub async fn fetch(
        &self,
        url: &str,
        page: Option<&Page>,
    ) -> Result<CrawlResult, BrowserError> {
        // 1. Try HTTP GET first
        match self.try_http(url) {
            Ok(result) => {
                // 2. Check if the response has meaningful content
                if self.looks_complete(&result.body) {
                    return Ok(result);
                }
                // Content looks JS-rendered — try browser if available
                if let Some(p) = page {
                    self.fetch_with_browser(p, url).await
                } else {
                    // No browser available, return what we have
                    Ok(result)
                }
            }
            Err(_) => {
                // HTTP failed entirely — try browser
                if let Some(p) = page {
                    self.fetch_with_browser(p, url).await
                } else {
                    Err(BrowserError::ActionFailed(format!(
                        "HTTP fetch failed and no browser page available for: {url}"
                    )))
                }
            }
        }
    }

    /// Perform a blocking HTTP GET and return the result.
    fn try_http(&self, url: &str) -> Result<CrawlResult, BrowserError> {
        let resp = self
            .http_client
            .get(url)
            .header("User-Agent", &self.user_agent)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9")
            .call()
            .map_err(|e| BrowserError::ActionFailed(format!("HTTP request failed: {e}")))?;

        let status = resp.status().as_u16();
        let content_type: Option<String> = resp
            .headers()
            .get("content-type")
            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
            .map(|s: &str| s.to_string());

        let final_url: String = resp
            .headers()
            .get("location")
            .and_then(|v: &ureq::http::HeaderValue| v.to_str().ok())
            .map(|s: &str| s.to_string())
            .unwrap_or_else(|| url.to_string());

        let body = resp
            .into_body()
            .read_to_string()
            .map_err(|e| BrowserError::ActionFailed(format!("Failed to read response body: {e}")))?;

        Ok(CrawlResult {
            url: final_url,
            body,
            status,
            source: CrawlSource::Http,
            content_type,
            unchanged: false,
        })
    }

    /// Navigate a browser page to the URL and extract the rendered HTML.
    async fn fetch_with_browser(
        &self,
        page: &Page,
        url: &str,
    ) -> Result<CrawlResult, BrowserError> {
        let nav = page.navigate(url, WaitUntil::NetworkIdle).await?;

        let status = nav.status_code.unwrap_or(200);

        // Get the fully rendered HTML from the page
        let result = page
            .evaluate_expression("document.documentElement.outerHTML")
            .await?;

        let body = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        Ok(CrawlResult {
            url: nav.url,
            body,
            status,
            source: CrawlSource::Browser,
            content_type: Some("text/html".to_string()),
            unchanged: false,
        })
    }

    /// Heuristic: does the HTTP response body look like fully rendered content?
    ///
    /// Returns `false` (needs browser) when:
    /// - Body is shorter than `min_content_length`
    /// - Body has `<noscript>` with redirect/warning text
    /// - Body is dominated by a single framework root with no inner content
    /// - Body has very little visible text relative to its size
    fn looks_complete(&self, body: &str) -> bool {
        // Too short — probably a JS shell
        if body.len() < self.min_content_length {
            return false;
        }

        let lower = body.to_lowercase();

        // Noscript tags with content suggest the page needs JS
        if let Some(ns_start) = lower.find("<noscript") {
            if let Some(ns_end) = lower[ns_start..].find("</noscript>") {
                let noscript_content = &body[ns_start..ns_start + ns_end];
                // If noscript has meaningful content (redirect, enable JS message),
                // the real content likely requires JS
                let nc_lower = noscript_content.to_lowercase();
                if nc_lower.contains("enable javascript")
                    || nc_lower.contains("javascript is required")
                    || nc_lower.contains("you need to enable")
                    || nc_lower.contains("please enable")
                    || nc_lower.contains("meta http-equiv=\"refresh\"")
                {
                    return false;
                }
            }
        }

        // Common SPA framework root divs with no content
        let spa_markers = [
            "<div id=\"root\"></div>",
            "<div id=\"app\"></div>",
            "<div id=\"__next\"></div>",
            "<div id=\"__nuxt\"></div>",
            "<div id=\"root\"> </div>",
            "<div id=\"app\"> </div>",
        ];
        for marker in &spa_markers {
            if lower.contains(marker) {
                return false;
            }
        }

        // Check text-to-markup ratio — JS shell pages have very little text
        let text_len = extract_visible_text_length(&lower);
        // If less than 5% of the body is visible text and body is large,
        // it's probably a JS shell
        if body.len() > 2000 && text_len < body.len() / 20 {
            return false;
        }

        true
    }
}

impl Default for AdaptiveCrawler {
    fn default() -> Self {
        Self::new()
    }
}

/// Rough estimate of visible text length by stripping tags.
fn extract_visible_text_length(html: &str) -> usize {
    let mut in_tag = false;
    let mut in_script = false;
    let mut in_style = false;
    let mut text_len = 0;
    let bytes = html.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        if bytes[i] == b'<' {
            in_tag = true;
            // Check for script/style opening
            if i + 7 < len {
                let slice = &html[i..std::cmp::min(i + 10, len)].to_lowercase();
                if slice.starts_with("<script") {
                    in_script = true;
                } else if slice.starts_with("<style") {
                    in_style = true;
                } else if slice.starts_with("</script") {
                    in_script = false;
                } else if slice.starts_with("</style") {
                    in_style = false;
                }
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'>' {
            in_tag = false;
            i += 1;
            continue;
        }
        if !in_tag && !in_script && !in_style && !bytes[i].is_ascii_whitespace() {
            text_len += 1;
        }
        i += 1;
    }
    text_len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_looks_complete_with_real_content() {
        let crawler = AdaptiveCrawler::new();
        let html = format!(
            "<html><body><h1>Hello World</h1><p>{}</p></body></html>",
            "Lorem ipsum dolor sit amet. ".repeat(100)
        );
        assert!(crawler.looks_complete(&html));
    }

    #[test]
    fn test_looks_incomplete_spa_shell() {
        let crawler = AdaptiveCrawler::new();
        let html = r#"<html><head><script src="app.js"></script></head><body><div id="root"></div></body></html>"#;
        assert!(!crawler.looks_complete(html));
    }

    #[test]
    fn test_looks_incomplete_noscript_warning() {
        let crawler = AdaptiveCrawler::new();
        let html = format!(
            r#"<html><body><noscript>You need to enable JavaScript to run this app.</noscript><div id="root"></div>{}</body></html>"#,
            "x".repeat(2000)
        );
        assert!(!crawler.looks_complete(&html));
    }

    #[test]
    fn test_looks_incomplete_too_short() {
        let crawler = AdaptiveCrawler::new();
        assert!(!crawler.looks_complete("<html><body></body></html>"));
    }

    #[test]
    fn test_crawl_source_variants() {
        assert_ne!(CrawlSource::Http, CrawlSource::Browser);
    }

    #[test]
    fn test_extract_visible_text_length() {
        let html = "<p>Hello</p><script>var x = 1;</script><p>World</p>";
        let len = extract_visible_text_length(html);
        assert_eq!(len, 10); // "Hello" + "World"
    }
}
