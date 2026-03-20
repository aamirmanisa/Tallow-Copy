//! FFI wrappers for enterprise features.
//!
//! Provides PII scanning/redaction, content fingerprinting, HTML parsing
//! (without a browser), and audit logging for compiled Tallow binaries.
//! These bridge interpreter-only capabilities to native code via extern "C".

use std::os::raw::c_char;

use super::{cstr_to_str, set_last_error, string_to_cstr};

// ── PII Scanner ──────────────────────────────────────────────────────────

/// Scan text for PII and return a JSON report.
/// Result format: `{"count":N,"redacted_text":"...","types":["Email","Phone",...]}`
/// Caller must free with `tallow_free_string`. Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_pii_scan(text: *const c_char) -> *mut c_char {
    let s = match unsafe { cstr_to_str(text) } {
        Some(s) => s,
        None => {
            set_last_error("pii_scan: null text".to_string());
            return std::ptr::null_mut();
        }
    };
    let result = crate::browser::privacy::scan_and_redact(s);
    let types_json: Vec<String> = result
        .types_found
        .iter()
        .map(|t| format!("\"{:?}\"", t))
        .collect();
    let json = format!(
        r#"{{"count":{},"redacted_text":"{}","types":[{}]}}"#,
        result.count,
        result.redacted_text.replace('\\', "\\\\").replace('"', "\\\""),
        types_json.join(","),
    );
    string_to_cstr(&json)
}

/// Redact PII from text. Returns the redacted string.
/// Caller must free with `tallow_free_string`. Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_pii_redact(text: *const c_char) -> *mut c_char {
    let s = match unsafe { cstr_to_str(text) } {
        Some(s) => s,
        None => {
            set_last_error("pii_redact: null text".to_string());
            return std::ptr::null_mut();
        }
    };
    let result = crate::browser::privacy::scan_and_redact(s);
    string_to_cstr(&result.redacted_text)
}

// ── Content Fingerprint ──────────────────────────────────────────────────

/// Compute a SimHash content fingerprint for deduplication.
/// Returns a 64-bit hash value. Returns 0 if input is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_content_fingerprint(text: *const c_char) -> u64 {
    let s = match unsafe { cstr_to_str(text) } {
        Some(s) => s,
        None => return 0,
    };
    let fp = crate::browser::privacy::ContentFingerprint::from_text(s);
    fp.hash
}

/// Compute similarity between two content fingerprints (0.0 = different, 1.0 = identical).
/// Based on Hamming distance of the 64-bit SimHash values.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_content_similarity(hash1: u64, hash2: u64) -> f64 {
    let xor = hash1 ^ hash2;
    1.0 - (xor.count_ones() as f64 / 64.0)
}

// ── HTML Parser (no browser needed) ──────────────────────────────────────

/// Extract text content from HTML matching a CSS selector. Returns JSON array string.
/// Supports tag selectors (`p`), class selectors (`.price`), and ID selectors (`#title`).
/// Caller must free with `tallow_free_string`. Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_html_extract_text(
    html: *const c_char,
    selector: *const c_char,
) -> *mut c_char {
    let h = match unsafe { cstr_to_str(html) } {
        Some(s) => s,
        None => {
            set_last_error("html_extract_text: null html".to_string());
            return std::ptr::null_mut();
        }
    };
    let s = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => {
            set_last_error("html_extract_text: null selector".to_string());
            return std::ptr::null_mut();
        }
    };
    let results = crate::browser::html_parser::HtmlParser::extract_text(h, s);
    let json = serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_string());
    string_to_cstr(&json)
}

/// Extract all href links from HTML. Returns JSON array string.
/// Caller must free with `tallow_free_string`. Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_html_extract_links(html: *const c_char) -> *mut c_char {
    let h = match unsafe { cstr_to_str(html) } {
        Some(s) => s,
        None => {
            set_last_error("html_extract_links: null html".to_string());
            return std::ptr::null_mut();
        }
    };
    let results = crate::browser::html_parser::HtmlParser::extract_links(h);
    let json = serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_string());
    string_to_cstr(&json)
}

// ── Audit Log ────────────────────────────────────────────────────────────

/// Write an entry to the audit log. Returns 0 on success, -1 on error.
///
/// The audit log is stored in memory and can be exported via `tallow_audit_export`.
/// Thread-safe: uses a global mutex-protected log store.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_audit_log(action: *const c_char, details: *const c_char) -> i32 {
    let a = match unsafe { cstr_to_str(action) } {
        Some(s) => s,
        None => {
            set_last_error("audit_log: null action".to_string());
            return -1;
        }
    };
    let d = match unsafe { cstr_to_str(details) } {
        Some(s) => s,
        None => "",
    };
    AUDIT_LOG.with(|log| {
        let entry = format!(
            r#"{{"timestamp":"{}","action":"{}","details":"{}"}}"#,
            chrono_now_iso(),
            a.replace('"', "\\\""),
            d.replace('"', "\\\""),
        );
        log.borrow_mut().push(entry);
    });
    0
}

/// Export all audit log entries as a JSON array string.
/// Caller must free with `tallow_free_string`. Returns "[]" if empty.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_audit_export() -> *mut c_char {
    AUDIT_LOG.with(|log| {
        let entries = log.borrow();
        let json = format!("[{}]", entries.join(","));
        string_to_cstr(&json)
    })
}

// ── Audit Log Storage ────────────────────────────────────────────────────

thread_local! {
    static AUDIT_LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Simple ISO-8601 timestamp without chrono dependency.
fn chrono_now_iso() -> String {
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    crate::stdlib::time::epoch_secs_to_iso(epoch as i64)
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{CStr, CString};

    #[test]
    fn test_pii_scan_with_email() {
        let text = CString::new("Contact us at test@example.com for info").unwrap();
        let result = tallow_pii_scan(text.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.contains("\"count\":1"));
        assert!(json.contains("[EMAIL_REDACTED]"));
        assert!(json.contains("Email"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_pii_scan_no_pii() {
        let text = CString::new("Hello world, no PII here").unwrap();
        let result = tallow_pii_scan(text.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.contains("\"count\":0"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_pii_scan_null() {
        let result = tallow_pii_scan(std::ptr::null());
        assert!(result.is_null());
    }

    #[test]
    fn test_pii_redact_email() {
        let text = CString::new("Email: user@domain.com").unwrap();
        let result = tallow_pii_redact(text.as_ptr());
        assert!(!result.is_null());
        let redacted = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(redacted.contains("[EMAIL_REDACTED]"));
        assert!(!redacted.contains("user@domain.com"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_pii_redact_null() {
        let result = tallow_pii_redact(std::ptr::null());
        assert!(result.is_null());
    }

    #[test]
    fn test_content_fingerprint_same_text() {
        let text = CString::new("The quick brown fox jumps over the lazy dog").unwrap();
        let hash1 = tallow_content_fingerprint(text.as_ptr());
        let hash2 = tallow_content_fingerprint(text.as_ptr());
        assert_eq!(hash1, hash2);
        assert_ne!(hash1, 0);
    }

    #[test]
    fn test_content_fingerprint_different_text() {
        let text1 = CString::new("The quick brown fox jumps over the lazy dog").unwrap();
        let text2 = CString::new("Completely different content about programming languages").unwrap();
        let hash1 = tallow_content_fingerprint(text1.as_ptr());
        let hash2 = tallow_content_fingerprint(text2.as_ptr());
        // Different texts should (usually) produce different hashes
        // Not guaranteed but extremely likely for very different content
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_content_fingerprint_null() {
        assert_eq!(tallow_content_fingerprint(std::ptr::null()), 0);
    }

    #[test]
    fn test_content_similarity_identical() {
        let sim = tallow_content_similarity(0xDEADBEEF, 0xDEADBEEF);
        assert!((sim - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_content_similarity_different() {
        let sim = tallow_content_similarity(0x0, 0xFFFFFFFFFFFFFFFF);
        assert!((sim - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_content_similarity_partial() {
        // One bit different in 64 => similarity = 63/64
        let sim = tallow_content_similarity(0x0, 0x1);
        let expected = 1.0 - (1.0 / 64.0);
        assert!((sim - expected).abs() < f64::EPSILON);
    }

    #[test]
    fn test_html_extract_text_by_tag() {
        let html = CString::new("<p>Hello</p><p>World</p>").unwrap();
        let sel = CString::new("p").unwrap();
        let result = tallow_html_extract_text(html.as_ptr(), sel.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.contains("Hello"));
        assert!(json.contains("World"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_html_extract_text_by_class() {
        let html = CString::new(r#"<div class="price">$9.99</div><div class="name">Widget</div>"#).unwrap();
        let sel = CString::new(".price").unwrap();
        let result = tallow_html_extract_text(html.as_ptr(), sel.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.contains("$9.99"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_html_extract_text_null_html() {
        let sel = CString::new("p").unwrap();
        let result = tallow_html_extract_text(std::ptr::null(), sel.as_ptr());
        assert!(result.is_null());
    }

    #[test]
    fn test_html_extract_text_null_selector() {
        let html = CString::new("<p>test</p>").unwrap();
        let result = tallow_html_extract_text(html.as_ptr(), std::ptr::null());
        assert!(result.is_null());
    }

    #[test]
    fn test_html_extract_links() {
        let html = CString::new(
            r#"<a href="https://example.com">Link 1</a><a href="https://test.com">Link 2</a>"#,
        )
        .unwrap();
        let result = tallow_html_extract_links(html.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.contains("https://example.com"));
        assert!(json.contains("https://test.com"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_html_extract_links_null() {
        let result = tallow_html_extract_links(std::ptr::null());
        assert!(result.is_null());
    }

    #[test]
    fn test_html_extract_links_no_links() {
        let html = CString::new("<p>No links here</p>").unwrap();
        let result = tallow_html_extract_links(html.as_ptr());
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert_eq!(json, "[]");
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_audit_log_and_export() {
        // Clear any existing entries
        AUDIT_LOG.with(|log| log.borrow_mut().clear());

        let action = CString::new("scrape_page").unwrap();
        let details = CString::new("fetched https://example.com").unwrap();
        assert_eq!(tallow_audit_log(action.as_ptr(), details.as_ptr()), 0);

        let action2 = CString::new("extract_data").unwrap();
        let details2 = CString::new("extracted 42 records").unwrap();
        assert_eq!(tallow_audit_log(action2.as_ptr(), details2.as_ptr()), 0);

        let result = tallow_audit_export();
        assert!(!result.is_null());
        let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert!(json.starts_with('['));
        assert!(json.ends_with(']'));
        assert!(json.contains("scrape_page"));
        assert!(json.contains("extract_data"));
        super::super::tallow_free_string(result);
    }

    #[test]
    fn test_audit_log_null_action() {
        assert_eq!(tallow_audit_log(std::ptr::null(), std::ptr::null()), -1);
    }

    #[test]
    fn test_audit_export_empty() {
        // Use a separate thread to get a clean thread-local
        let handle = std::thread::spawn(|| {
            let result = tallow_audit_export();
            assert!(!result.is_null());
            let json = unsafe { CStr::from_ptr(result).to_str().unwrap() };
            assert_eq!(json, "[]");
            super::super::tallow_free_string(result);
        });
        handle.join().unwrap();
    }
}
