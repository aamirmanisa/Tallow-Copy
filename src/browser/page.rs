//! Page handle for browser navigation and DOM interaction.
//!
//! Provides the Page type representing a browser tab/target, with methods
//! for navigation, lifecycle event waiting, and element querying.

use std::time::Duration;

use serde_json::{json, Value};

use super::cdp::CdpClient;
use super::element::ElementHandle;
use super::error::{map_chrome_net_error, BrowserError};

/// Which lifecycle event to wait for during navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitUntil {
    /// Wait for the `load` event.
    Load,
    /// Wait for the `DOMContentLoaded` event.
    DomContentLoaded,
    /// Wait until there are no network connections for 500ms.
    NetworkIdle,
    /// Wait until there are no more than 2 network connections for 500ms.
    NetworkAlmostIdle,
}

impl WaitUntil {
    /// Returns the CDP lifecycle event name for this wait condition.
    pub fn as_cdp_name(&self) -> &'static str {
        match self {
            WaitUntil::Load => "load",
            WaitUntil::DomContentLoaded => "DOMContentLoaded",
            WaitUntil::NetworkIdle => "networkIdle",
            WaitUntil::NetworkAlmostIdle => "networkAlmostIdle",
        }
    }
}

/// Result of a successful page navigation.
#[derive(Debug, Clone)]
pub struct NavigationResult {
    /// The URL that was navigated to.
    pub url: String,
    /// The CDP frame ID for the main frame.
    pub frame_id: String,
    /// HTTP status code if available.
    pub status_code: Option<u16>,
}

/// A handle to a browser page (tab/target).
///
/// Clone-friendly since CdpClient uses Arc internals.
#[derive(Clone)]
pub struct Page {
    pub(crate) client: CdpClient,
    pub(crate) session_id: String,
    pub(crate) frame_id: String,
    pub(crate) timeout: Duration,
}

impl Page {
    /// Navigate to a URL and wait for the specified lifecycle event.
    pub async fn navigate(
        &self,
        url: &str,
        wait_until: WaitUntil,
    ) -> Result<NavigationResult, BrowserError> {
        // Enable lifecycle events
        self.client
            .send_command_with_session(
                "Page.setLifecycleEventsEnabled",
                Some(json!({"enabled": true})),
                &self.session_id,
            )
            .await?;

        // Subscribe to events before navigating
        let mut events = self.client.subscribe();

        // Send navigation command
        let result = self
            .client
            .send_command_with_session(
                "Page.navigate",
                Some(json!({"url": url})),
                &self.session_id,
            )
            .await?;

        // Check for errorText in navigation response
        if let Some(error_text) = result.get("errorText").and_then(|v| v.as_str()) {
            if !error_text.is_empty() {
                return Err(BrowserError::NavigationFailed(map_chrome_net_error(
                    error_text,
                )));
            }
        }

        let frame_id = result
            .get("frameId")
            .and_then(|v| v.as_str())
            .unwrap_or(&self.frame_id)
            .to_string();

        let target_event = wait_until.as_cdp_name();

        // Wait for the lifecycle event with timeout
        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Ok(evt)) => {
                    if evt.method == "Page.lifecycleEvent" {
                        if let Some(ref params) = evt.params {
                            let event_name = params.get("name").and_then(|v| v.as_str());
                            let event_frame =
                                params.get("frameId").and_then(|v| v.as_str());
                            if event_name == Some(target_event)
                                && event_frame == Some(&frame_id)
                            {
                                return Ok(NavigationResult {
                                    url: url.to_string(),
                                    frame_id,
                                    status_code: None,
                                });
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    // Broadcast lagged or closed, re-subscribe
                    events = self.client.subscribe();
                }
                Err(_) => {
                    return Err(BrowserError::Timeout {
                        operation: "navigate",
                        detail: format!("waiting for {target_event}"),
                    });
                }
            }
        }
    }

    /// Reload the current page and wait for the specified lifecycle event.
    pub async fn reload(&self, wait_until: WaitUntil) -> Result<(), BrowserError> {
        let mut events = self.client.subscribe();

        self.client
            .send_command_with_session(
                "Page.reload",
                Some(json!({"ignoreCache": false})),
                &self.session_id,
            )
            .await?;

        let target_event = wait_until.as_cdp_name();
        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Ok(evt)) => {
                    if evt.method == "Page.lifecycleEvent" {
                        if let Some(ref params) = evt.params {
                            if params.get("name").and_then(|v| v.as_str())
                                == Some(target_event)
                            {
                                return Ok(());
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    events = self.client.subscribe();
                }
                Err(_) => {
                    return Err(BrowserError::Timeout {
                        operation: "reload",
                        detail: format!("waiting for {target_event}"),
                    });
                }
            }
        }
    }

    /// Navigate back in history.
    pub async fn go_back(&self) -> Result<(), BrowserError> {
        let history = self
            .client
            .send_command_with_session(
                "Page.getNavigationHistory",
                None,
                &self.session_id,
            )
            .await?;

        let current_index = history
            .get("currentIndex")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        if current_index <= 0 {
            return Ok(()); // Already at the beginning
        }

        let entries = history
            .get("entries")
            .and_then(|v| v.as_array())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "no navigation history entries".to_string(),
            })?;

        let prev_entry = &entries[(current_index - 1) as usize];
        let entry_id = prev_entry
            .get("id")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        self.client
            .send_command_with_session(
                "Page.navigateToHistoryEntry",
                Some(json!({"entryId": entry_id})),
                &self.session_id,
            )
            .await?;

        Ok(())
    }

    /// Navigate forward in history.
    pub async fn go_forward(&self) -> Result<(), BrowserError> {
        let history = self
            .client
            .send_command_with_session(
                "Page.getNavigationHistory",
                None,
                &self.session_id,
            )
            .await?;

        let current_index = history
            .get("currentIndex")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as usize;

        let entries = history
            .get("entries")
            .and_then(|v| v.as_array())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "no navigation history entries".to_string(),
            })?;

        if current_index + 1 >= entries.len() {
            return Ok(()); // Already at the end
        }

        let next_entry = &entries[current_index + 1];
        let entry_id = next_entry
            .get("id")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        self.client
            .send_command_with_session(
                "Page.navigateToHistoryEntry",
                Some(json!({"entryId": entry_id})),
                &self.session_id,
            )
            .await?;

        Ok(())
    }

    /// Get the current page URL via JavaScript evaluation.
    pub async fn url(&self) -> Result<String, BrowserError> {
        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": "window.location.href"})),
                &self.session_id,
            )
            .await?;

        Ok(extract_string_result(&result).unwrap_or_default())
    }

    /// Get the current page title via JavaScript evaluation.
    pub async fn title(&self) -> Result<String, BrowserError> {
        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": "document.title"})),
                &self.session_id,
            )
            .await?;

        Ok(extract_string_result(&result).unwrap_or_default())
    }

    /// Query a single element by CSS selector.
    ///
    /// Returns `Ok(None)` if no element matches.
    pub async fn query_selector(
        &self,
        selector: &str,
    ) -> Result<Option<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(selector);
        let expression = format!("document.querySelector('{escaped}')");

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": expression, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let obj_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let subtype = obj.get("subtype").and_then(|v| v.as_str()).unwrap_or("");

        if obj_type == "object" && subtype != "null" {
            if let Some(object_id) = obj.get("objectId").and_then(|v| v.as_str()) {
                return Ok(Some(ElementHandle {
                    client: self.client.clone(),
                    session_id: self.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                }));
            }
        }

        Ok(None)
    }

    /// Query all elements matching a CSS selector.
    pub async fn query_selector_all(
        &self,
        selector: &str,
    ) -> Result<Vec<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(selector);
        let expression = format!("document.querySelectorAll('{escaped}')");

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": expression, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let object_id = match obj.get("objectId").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };

        // Get array properties
        let props = self
            .client
            .send_command_with_session(
                "Runtime.getProperties",
                Some(json!({
                    "objectId": object_id,
                    "ownProperties": true,
                })),
                &self.session_id,
            )
            .await?;

        let mut elements = Vec::new();
        if let Some(descriptors) = props.get("result").and_then(|v| v.as_array()) {
            for desc in descriptors {
                let name = desc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                // Only take numeric indices (skip "length" and prototype properties)
                if name.parse::<usize>().is_ok() {
                    if let Some(value) = desc.get("value") {
                        if let Some(oid) = value.get("objectId").and_then(|v| v.as_str()) {
                            elements.push(ElementHandle {
                                client: self.client.clone(),
                                session_id: self.session_id.clone(),
                                remote_object_id: oid.to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(elements)
    }

    /// Query a single element by XPath expression.
    ///
    /// Returns `Ok(None)` if no element matches.
    pub async fn query_xpath(
        &self,
        expression: &str,
    ) -> Result<Option<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(expression);
        let js = format!(
            "document.evaluate('{}', document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue",
            escaped
        );

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": js, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let obj_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let subtype = obj.get("subtype").and_then(|v| v.as_str()).unwrap_or("");

        if obj_type == "object" && subtype != "null" {
            if let Some(object_id) = obj.get("objectId").and_then(|v| v.as_str()) {
                return Ok(Some(ElementHandle {
                    client: self.client.clone(),
                    session_id: self.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                }));
            }
        }

        Ok(None)
    }

    /// Query all elements matching an XPath expression.
    pub async fn query_xpath_all(
        &self,
        expression: &str,
    ) -> Result<Vec<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(expression);
        let js = format!(
            "(function() {{ var result = document.evaluate('{}', document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); var nodes = []; for (var i = 0; i < result.snapshotLength; i++) nodes.push(result.snapshotItem(i)); return nodes; }})()",
            escaped
        );

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": js, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let object_id = match obj.get("objectId").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };

        // Get array properties -- same pattern as query_selector_all
        let props = self
            .client
            .send_command_with_session(
                "Runtime.getProperties",
                Some(json!({
                    "objectId": object_id,
                    "ownProperties": true,
                })),
                &self.session_id,
            )
            .await?;

        let mut elements = Vec::new();
        if let Some(descriptors) = props.get("result").and_then(|v| v.as_array()) {
            for desc in descriptors {
                let name = desc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if name.parse::<usize>().is_ok() {
                    if let Some(value) = desc.get("value") {
                        if let Some(oid) = value.get("objectId").and_then(|v| v.as_str()) {
                            elements.push(ElementHandle {
                                client: self.client.clone(),
                                session_id: self.session_id.clone(),
                                remote_object_id: oid.to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(elements)
    }

    /// Wait for an element matching the selector to appear in the DOM.
    ///
    /// Polls every 50ms until the element is found or timeout expires.
    pub async fn wait_for_selector(
        &self,
        selector: &str,
        timeout: Option<Duration>,
    ) -> Result<ElementHandle, BrowserError> {
        let timeout = timeout.unwrap_or(self.timeout);
        let deadline = tokio::time::Instant::now() + timeout;

        loop {
            if let Some(el) = self.query_selector(selector).await? {
                return Ok(el);
            }

            if tokio::time::Instant::now() >= deadline {
                return Err(BrowserError::Timeout {
                    operation: "wait_for_selector",
                    detail: selector.to_string(),
                });
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// Extract a string value from a Runtime.evaluate result.
fn extract_string_result(result: &Value) -> Option<String> {
    result
        .get("result")
        .and_then(|r| r.get("value"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Escape a string for use inside a JavaScript single-quoted string.
pub(crate) fn escape_js_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wait_until_as_cdp_name() {
        assert_eq!(WaitUntil::Load.as_cdp_name(), "load");
        assert_eq!(WaitUntil::DomContentLoaded.as_cdp_name(), "DOMContentLoaded");
        assert_eq!(WaitUntil::NetworkIdle.as_cdp_name(), "networkIdle");
        assert_eq!(
            WaitUntil::NetworkAlmostIdle.as_cdp_name(),
            "networkAlmostIdle"
        );
    }

    #[test]
    fn test_navigation_result_construction() {
        let result = NavigationResult {
            url: "https://example.com".to_string(),
            frame_id: "F1".to_string(),
            status_code: Some(200),
        };
        assert_eq!(result.url, "https://example.com");
        assert_eq!(result.frame_id, "F1");
        assert_eq!(result.status_code, Some(200));
    }

    #[test]
    fn test_navigation_result_no_status() {
        let result = NavigationResult {
            url: "about:blank".to_string(),
            frame_id: "F2".to_string(),
            status_code: None,
        };
        assert!(result.status_code.is_none());
    }

    #[test]
    fn test_escape_js_string_basic() {
        assert_eq!(escape_js_string("div.class"), "div.class");
    }

    #[test]
    fn test_escape_js_string_quotes() {
        assert_eq!(escape_js_string("a[href='test']"), "a[href=\\'test\\']");
    }

    #[test]
    fn test_escape_js_string_backslash() {
        assert_eq!(escape_js_string("a\\b"), "a\\\\b");
    }

    #[test]
    fn test_escape_js_string_newlines() {
        assert_eq!(escape_js_string("a\nb\rc"), "a\\nb\\rc");
    }

    #[test]
    fn test_extract_string_result_valid() {
        let val = serde_json::json!({
            "result": {
                "type": "string",
                "value": "https://example.com"
            }
        });
        assert_eq!(
            extract_string_result(&val),
            Some("https://example.com".to_string())
        );
    }

    #[test]
    fn test_extract_string_result_null() {
        let val = serde_json::json!({
            "result": {
                "type": "undefined"
            }
        });
        assert_eq!(extract_string_result(&val), None);
    }

    #[test]
    fn test_query_xpath_js_expression_generation() {
        let expr = "//div[@class='test']";
        let escaped = escape_js_string(expr);
        let js = format!(
            "document.evaluate('{}', document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue",
            escaped
        );
        assert!(js.contains("document.evaluate('//div[@class=\\'test\\']'"));
        assert!(js.contains("FIRST_ORDERED_NODE_TYPE"));
        assert!(js.contains("singleNodeValue"));
    }

    #[test]
    fn test_query_xpath_all_js_expression_generation() {
        let expr = "//a[@href]";
        let escaped = escape_js_string(expr);
        let js = format!(
            "(function() {{ var result = document.evaluate('{}', document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); var nodes = []; for (var i = 0; i < result.snapshotLength; i++) nodes.push(result.snapshotItem(i)); return nodes; }})()",
            escaped
        );
        assert!(js.contains("document.evaluate('//a[@href]'"));
        assert!(js.contains("ORDERED_NODE_SNAPSHOT_TYPE"));
        assert!(js.contains("snapshotLength"));
        assert!(js.contains("snapshotItem"));
    }

    #[test]
    fn test_query_xpath_escapes_special_chars() {
        let expr = "//div[contains(text(), 'it\\'s')]";
        let escaped = escape_js_string(expr);
        // The single quotes inside should be escaped
        assert!(escaped.contains("\\'"));
    }

    #[test]
    fn test_chrome_net_error_mapping_in_navigate() {
        // Test all major Chrome net:: error patterns
        use super::super::error::{map_chrome_net_error, NavigationError};

        let dns = map_chrome_net_error("net::ERR_NAME_NOT_RESOLVED");
        assert!(matches!(dns, NavigationError::DnsFailure(_)));

        let ssl = map_chrome_net_error("net::ERR_SSL_PROTOCOL_ERROR");
        assert!(matches!(ssl, NavigationError::SslError(_)));

        let ssl_cert = map_chrome_net_error("net::ERR_CERT_AUTHORITY_INVALID");
        assert!(matches!(ssl_cert, NavigationError::SslError(_)));

        let timeout = map_chrome_net_error("net::ERR_CONNECTION_TIMED_OUT");
        assert!(matches!(timeout, NavigationError::Timeout));

        let refused = map_chrome_net_error("net::ERR_CONNECTION_REFUSED");
        assert!(matches!(refused, NavigationError::ConnectionRefused));

        let other = map_chrome_net_error("net::ERR_ABORTED");
        assert!(matches!(other, NavigationError::ChromeNetError(_)));
    }
}
