//! HTTP fetch runtime wrapper.
//!
//! Provides `extern "C"` functions for performing synchronous HTTP requests
//! via ureq. This is the compiled-binary equivalent of the interpreter's
//! built-in `fetch()` function.

use std::ffi::c_void;
use std::os::raw::c_char;

use super::{cstr_to_str, set_last_error, string_to_cstr};

// ── Response Handle ─────────────────────────────────────────────────────────

/// Opaque response type passed across FFI boundary as *mut c_void.
struct FetchResponse {
    status: u16,
    body: String,
    url: String,
}

// ── FFI Functions ───────────────────────────────────────────────────────────

/// Perform an HTTP GET request. Returns an opaque response handle, or null on error.
///
/// The caller must free the handle with tallow_response_free().
#[unsafe(no_mangle)]
pub extern "C" fn tallow_fetch(url: *const c_char) -> *mut c_void {
    let url_str = match unsafe { cstr_to_str(url) } {
        Some(s) => s,
        None => {
            set_last_error("fetch: null or invalid URL".to_string());
            return std::ptr::null_mut();
        }
    };

    match ureq::get(url_str).call() {
        Ok(response) => response_to_handle(response, url_str),
        Err(e) => {
            set_last_error(format!("fetch: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Perform an HTTP request with an explicit method and body.
/// Returns an opaque response handle, or null on error.
///
/// - `url`: null-terminated URL string.
/// - `method`: null-terminated method name (case-insensitive; a leading `.`
///   such as `.POST` from Tallow's DotIdent literals is tolerated).
/// - `body`: request body bytes, or null for an empty body.
/// - `body_len`: number of valid bytes in `body` (ignored when body is null).
///
/// The caller must free the handle with tallow_response_free().
#[unsafe(no_mangle)]
pub extern "C" fn tallow_fetch_method(
    url: *const c_char,
    method: *const c_char,
    body: *const c_char,
    body_len: i64,
) -> *mut c_void {
    let url_str = match unsafe { cstr_to_str(url) } {
        Some(s) => s,
        None => {
            set_last_error("fetch_method: null or invalid URL".to_string());
            return std::ptr::null_mut();
        }
    };
    // Normalize the method: tolerate ".POST" (Tallow DotIdent) and lowercase.
    let method_str = unsafe { cstr_to_str(method) }
        .unwrap_or("GET")
        .trim_start_matches('.')
        .to_uppercase();
    let body_bytes: Vec<u8> = if body.is_null() || body_len <= 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(body as *const u8, body_len as usize) }.to_vec()
    };

    let result = match method_str.as_str() {
        "GET" => ureq::get(url_str).call(),
        "POST" => ureq::post(url_str).send(body_bytes),
        "PUT" => ureq::put(url_str).send(body_bytes),
        "PATCH" => ureq::patch(url_str).send(body_bytes),
        "DELETE" => ureq::delete(url_str).call(),
        "HEAD" => ureq::head(url_str).call(),
        "OPTIONS" => ureq::options(url_str).call(),
        other => {
            set_last_error(format!(
                "fetch_method: unsupported HTTP method '{other}' (supported: GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS)"
            ));
            return std::ptr::null_mut();
        }
    };

    match result {
        Ok(response) => response_to_handle(response, url_str),
        Err(e) => {
            set_last_error(format!("fetch_method({method_str}): {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Shared response-handle construction for both fetch entry points.
fn response_to_handle(response: ureq::http::Response<ureq::Body>, url: &str) -> *mut c_void {
    let status = response.status().as_u16();
    let body = match response.into_body().read_to_string() {
        Ok(s) => s,
        Err(e) => {
            set_last_error(format!("fetch: failed to read body: {e}"));
            return std::ptr::null_mut();
        }
    };
    let resp = Box::new(FetchResponse {
        status,
        body,
        url: url.to_string(),
    });
    Box::into_raw(resp) as *mut c_void
}

/// Get the HTTP status code from a response handle.
/// Returns -1 if the handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_response_status(handle: *mut c_void) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let resp = unsafe { &*(handle as *const FetchResponse) };
    resp.status as i32
}

/// Get the response body as a C string. Caller must free with tallow_free_string().
/// Returns null if the handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_response_body(handle: *mut c_void) -> *mut c_char {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let resp = unsafe { &*(handle as *const FetchResponse) };
    string_to_cstr(&resp.body)
}

/// Get the final URL (after redirects) as a C string. Caller must free with tallow_free_string().
/// Returns null if the handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_response_url(handle: *mut c_void) -> *mut c_char {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let resp = unsafe { &*(handle as *const FetchResponse) };
    string_to_cstr(&resp.url)
}

/// Free a response handle previously returned by tallow_fetch().
/// Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_response_free(handle: *mut c_void) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle as *mut FetchResponse));
        }
    }
}
