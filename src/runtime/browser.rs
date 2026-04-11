//! Browser automation runtime wrappers.
//!
//! Provides `extern "C"` functions wrapping the async browser module
//! for use by compiled Tallow binaries. Each function uses the global
//! tokio runtime via `get_runtime().block_on()` to bridge async → sync.
//!
//! Opaque handles are `Box::into_raw()` pointers. The caller must
//! free them via the corresponding `_close` / `_free` functions.

use std::ffi::c_void;
use std::os::raw::c_char;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::browser::cdp::CdpClient;
use crate::browser::element::ElementHandle;
use crate::browser::interaction::ClickOptions;
use crate::browser::page::{CookieConsentStrategy, Page, WaitUntil};
use crate::browser::process::{BrowserConfig, BrowserProcess};

use super::{cstr_to_str, get_runtime, set_last_error, string_to_cstr};

// ── Browser Handle ──────────────────────────────────────────────────────────

/// Wraps a browser process and its CDP client as a single opaque handle.
struct BrowserHandle {
    _process: BrowserProcess,
    client: CdpClient,
}

/// Safety-net flag: register atexit only once.
static ATEXIT_REGISTERED: AtomicBool = AtomicBool::new(false);

// ── Browser Lifecycle ───────────────────────────────────────────────────────

/// Launch a browser process. Returns an opaque handle (pointer).
/// `headless`: 1 = headless, 0 = headed.
/// Returns null on error (call tallow_last_error() for details).
#[unsafe(no_mangle)]
pub extern "C" fn tallow_browser_launch(headless: i32) -> *mut c_void {
    let rt = get_runtime();

    let config = BrowserConfig {
        headless: headless != 0,
        ..Default::default()
    };

    match rt.block_on(async {
        let process = BrowserProcess::launch(&config)?;
        let ws_url = process.ws_url.clone();
        let client = CdpClient::connect(&ws_url).await?;
        Ok::<_, crate::browser::error::BrowserError>((process, client))
    }) {
        Ok((process, client)) => {
            // Register atexit handler as safety net (once)
            if !ATEXIT_REGISTERED.swap(true, Ordering::SeqCst) {
                // Note: We can't do full cleanup in atexit since we don't
                // have the handle. The BrowserProcess Drop impl will kill
                // the child process when the handle is freed.
            }
            let handle = Box::new(BrowserHandle {
                _process: process,
                client,
            });
            Box::into_raw(handle) as *mut c_void
        }
        Err(e) => {
            set_last_error(format!("browser launch failed: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Close a browser and free its handle.
/// Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_browser_close(handle: *mut c_void) {
    if handle.is_null() {
        return;
    }
    // Dropping the BrowserHandle drops BrowserProcess, which kills the child
    unsafe {
        drop(Box::from_raw(handle as *mut BrowserHandle));
    }
}

/// Create a new page (tab) in the browser. Returns an opaque page handle.
/// Returns null on error. Free with `tallow_page_free`, NOT `tallow_browser_close`
/// (which only frees Browser handles — calling it on a Page would corrupt memory).
#[unsafe(no_mangle)]
pub extern "C" fn tallow_browser_new_page(handle: *mut c_void) -> *mut c_void {
    if handle.is_null() {
        set_last_error("new_page: null browser handle".to_string());
        return std::ptr::null_mut();
    }
    let browser = unsafe { &*(handle as *const BrowserHandle) };
    let rt = get_runtime();

    match rt.block_on(browser.client.create_page(None)) {
        Ok(page) => {
            let page_handle = Box::new(page);
            Box::into_raw(page_handle) as *mut c_void
        }
        Err(e) => {
            set_last_error(format!("new_page: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Page Navigation ─────────────────────────────────────────────────────────

/// Navigate a page to a URL. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_goto(page: *mut c_void, url: *const c_char) -> i32 {
    if page.is_null() {
        set_last_error("goto: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let url_str = match unsafe { cstr_to_str(url) } {
        Some(s) => s,
        None => {
            set_last_error("goto: null or invalid URL".to_string());
            return -1;
        }
    };
    let rt = get_runtime();

    // Use DomContentLoaded — fires earlier than load, avoids timeouts on headed browsers (Gap 4).
    match rt.block_on(page_ref.navigate(url_str, WaitUntil::DomContentLoaded)) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("goto: {e}"));
            -1
        }
    }
}

/// Get the page title. Returns a C string (caller must free) or null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_title(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("title: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();

    match rt.block_on(page_ref.title()) {
        Ok(title) => string_to_cstr(&title),
        Err(e) => {
            set_last_error(format!("title: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get the current page URL. Returns a C string (caller must free) or null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_url(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("url: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();

    match rt.block_on(page_ref.url()) {
        Ok(url) => string_to_cstr(&url),
        Err(e) => {
            set_last_error(format!("url: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Reload the current page. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_reload(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("reload: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();

    match rt.block_on(page_ref.reload(WaitUntil::DomContentLoaded)) {
        Ok(()) => 0,
        Err(e) => {
            set_last_error(format!("reload: {e}"));
            -1
        }
    }
}

// ── Element Queries ─────────────────────────────────────────────────────────

/// Query a single element by CSS selector. Returns an opaque element handle.
/// Returns null if no element matches or on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_query_selector(
    page: *mut c_void,
    selector: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("query_selector: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel_str = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => {
            set_last_error("query_selector: null or invalid selector".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();

    match rt.block_on(page_ref.query_selector(sel_str)) {
        Ok(Some(el)) => {
            let el_handle = Box::new(el);
            Box::into_raw(el_handle) as *mut c_void
        }
        Ok(None) => std::ptr::null_mut(),
        Err(e) => {
            set_last_error(format!("query_selector: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Query all elements matching a CSS selector. Returns an opaque array handle.
/// Returns null on error. Use tallow_array_len/tallow_array_get to iterate.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_query_selector_all(
    page: *mut c_void,
    selector: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("query_selector_all: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel_str = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => {
            set_last_error("query_selector_all: null or invalid selector".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();

    match rt.block_on(page_ref.query_selector_all(sel_str)) {
        Ok(elements) => {
            let arr: Vec<*mut c_void> = elements
                .into_iter()
                .map(|el| Box::into_raw(Box::new(el)) as *mut c_void)
                .collect();
            let arr_handle = Box::new(arr);
            Box::into_raw(arr_handle) as *mut c_void
        }
        Err(e) => {
            set_last_error(format!("query_selector_all: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Element Interaction ─────────────────────────────────────────────────────

/// Get the text content of an element. Caller must free with tallow_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_text(el: *mut c_void) -> *mut c_char {
    if el.is_null() {
        set_last_error("text: null element handle".to_string());
        return std::ptr::null_mut();
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();

    match rt.block_on(el_ref.text()) {
        Ok(text) => string_to_cstr(&text),
        Err(e) => {
            set_last_error(format!("text: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get the inner HTML of an element. Caller must free with tallow_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_inner_html(el: *mut c_void) -> *mut c_char {
    if el.is_null() {
        set_last_error("inner_html: null element handle".to_string());
        return std::ptr::null_mut();
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();

    match rt.block_on(el_ref.inner_html()) {
        Ok(html) => string_to_cstr(&html),
        Err(e) => {
            set_last_error(format!("inner_html: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get an attribute value from an element. Caller must free with tallow_free_string().
/// Returns null if the attribute doesn't exist or on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_attribute(
    el: *mut c_void,
    name: *const c_char,
) -> *mut c_char {
    if el.is_null() {
        set_last_error("attribute: null element handle".to_string());
        return std::ptr::null_mut();
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let attr_name = match unsafe { cstr_to_str(name) } {
        Some(s) => s,
        None => {
            set_last_error("attribute: null or invalid name".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();

    match rt.block_on(el_ref.attribute(attr_name)) {
        Ok(Some(val)) => string_to_cstr(&val),
        Ok(None) => std::ptr::null_mut(),
        Err(e) => {
            set_last_error(format!("attribute: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Click an element. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_click(el: *mut c_void) -> i32 {
    if el.is_null() {
        set_last_error("click: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();

    match rt.block_on(el_ref.click(ClickOptions::default())) {
        Ok(()) => 0,
        Err(e) => {
            set_last_error(format!("click: {e}"));
            -1
        }
    }
}

/// Type text into an element character by character.
/// `delay_ms`: delay between keystrokes in milliseconds (0 = no delay).
/// Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_type_text(
    el: *mut c_void,
    text: *const c_char,
    delay_ms: i32,
) -> i32 {
    if el.is_null() {
        set_last_error("type_text: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let text_str = match unsafe { cstr_to_str(text) } {
        Some(s) => s,
        None => {
            set_last_error("type_text: null or invalid text".to_string());
            return -1;
        }
    };
    let rt = get_runtime();
    let delay = if delay_ms > 0 {
        Some(delay_ms as u64)
    } else {
        None
    };

    match rt.block_on(el_ref.type_text(text_str, delay)) {
        Ok(()) => 0,
        Err(e) => {
            set_last_error(format!("type_text: {e}"));
            -1
        }
    }
}

/// Free an element handle. Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_free(el: *mut c_void) {
    if !el.is_null() {
        unsafe {
            drop(Box::from_raw(el as *mut ElementHandle));
        }
    }
}

// ── Array Helpers ───────────────────────────────────────────────────────────

/// Get the length of an element array returned by query_selector_all.
/// Returns -1 if the handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_array_len(arr: *mut c_void) -> i32 {
    if arr.is_null() {
        return -1;
    }
    let vec = unsafe { &*(arr as *const Vec<*mut c_void>) };
    vec.len() as i32
}

/// Get an element at index from an array. Does NOT remove it.
/// Returns null if index is out of bounds or array is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_array_get(arr: *mut c_void, index: i32) -> *mut c_void {
    if arr.is_null() || index < 0 {
        return std::ptr::null_mut();
    }
    let vec = unsafe { &*(arr as *const Vec<*mut c_void>) };
    let idx = index as usize;
    if idx >= vec.len() {
        return std::ptr::null_mut();
    }
    vec[idx]
}

/// Free an element array and all elements it contains.
/// Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_array_free(arr: *mut c_void) {
    if arr.is_null() {
        return;
    }
    let vec = unsafe { Box::from_raw(arr as *mut Vec<*mut c_void>) };
    // Free each element in the array
    for ptr in vec.iter() {
        if !ptr.is_null() {
            unsafe {
                drop(Box::from_raw(*ptr as *mut ElementHandle));
            }
        }
    }
    // Vec is dropped automatically
}

// ── Page Content ──────────────────────────────────────────────────────────

/// Get the full page HTML content. Caller must free with tallow_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_content(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("page_content: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(page_ref.evaluate_expression("document.documentElement.outerHTML")) {
        Ok(val) => string_to_cstr(val.as_str().unwrap_or("")),
        Err(e) => {
            set_last_error(format!("page_content: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Set the page HTML content. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_set_content(page: *mut c_void, html: *const c_char) -> i32 {
    if page.is_null() {
        set_last_error("set_content: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let html_str = match unsafe { cstr_to_str(html) } {
        Some(s) => s,
        None => {
            set_last_error("set_content: null or invalid html".to_string());
            return -1;
        }
    };
    let rt = get_runtime();
    let escaped = html_str.replace('\\', "\\\\").replace('`', "\\`");
    match rt.block_on(page_ref.evaluate_expression(&format!(
        "document.documentElement.innerHTML = `{}`",
        escaped
    ))) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("set_content: {e}"));
            -1
        }
    }
}

// ── Screenshots ───────────────────────────────────────────────────────────

/// Capture a full-page screenshot as base64-encoded PNG.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_screenshot(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("screenshot: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::visual::capture_screenshot(
        &page_ref.client,
        &page_ref.session_id,
    )) {
        Ok(png_bytes) => {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
            string_to_cstr(&b64)
        }
        Err(e) => {
            set_last_error(format!("screenshot: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Generate a PDF of the page as base64-encoded data.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_pdf(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("pdf: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    let opts = crate::browser::visual::PdfOptions::default();
    match rt.block_on(crate::browser::visual::print_to_pdf(
        &page_ref.client,
        &page_ref.session_id,
        &opts,
    )) {
        Ok(pdf_bytes) => {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&pdf_bytes);
            string_to_cstr(&b64)
        }
        Err(e) => {
            set_last_error(format!("pdf: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Cookies ───────────────────────────────────────────────────────────────

/// Get all cookies as a JSON array string.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_get_cookies(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("get_cookies: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::session::get_cookies(
        &page_ref.client,
        &page_ref.session_id,
    )) {
        Ok(cookies) => {
            let json = serde_json::to_string(&cookies).unwrap_or_else(|_| "[]".to_string());
            string_to_cstr(&json)
        }
        Err(e) => {
            set_last_error(format!("get_cookies: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Clear all cookies. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_clear_cookies(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("clear_cookies: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::session::clear_cookies(
        &page_ref.client,
        &page_ref.session_id,
    )) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("clear_cookies: {e}"));
            -1
        }
    }
}

// ── Emulation ─────────────────────────────────────────────────────────────

/// Set viewport size and device scale factor. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_set_viewport(
    page: *mut c_void,
    width: i32,
    height: i32,
    scale: f64,
) -> i32 {
    if page.is_null() {
        set_last_error("set_viewport: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::emulation::set_viewport(
        &page_ref.client,
        &page_ref.session_id,
        width as u32,
        height as u32,
        scale,
        false,
    )) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("set_viewport: {e}"));
            -1
        }
    }
}

/// Override user-agent string. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_set_user_agent(page: *mut c_void, ua: *const c_char) -> i32 {
    if page.is_null() {
        set_last_error("set_user_agent: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let ua_str = match unsafe { cstr_to_str(ua) } {
        Some(s) => s,
        None => {
            set_last_error("set_user_agent: null or invalid user-agent".to_string());
            return -1;
        }
    };
    let rt = get_runtime();
    match rt.block_on(crate::browser::emulation::set_user_agent(
        &page_ref.client,
        &page_ref.session_id,
        ua_str,
        "",   // platform — empty means unset
        "",   // accept-language — empty means unset
    )) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("set_user_agent: {e}"));
            -1
        }
    }
}

/// Override geolocation coordinates. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_set_geolocation(
    page: *mut c_void,
    lat: f64,
    lon: f64,
    accuracy: f64,
) -> i32 {
    if page.is_null() {
        set_last_error("set_geolocation: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::emulation::set_geolocation(
        &page_ref.client,
        &page_ref.session_id,
        lat,
        lon,
        accuracy,
    )) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("set_geolocation: {e}"));
            -1
        }
    }
}

// ── Element Operations ────────────────────────────────────────────────────

/// Get the outer HTML of an element. Caller must free with tallow_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_outer_html(el: *mut c_void) -> *mut c_char {
    if el.is_null() {
        set_last_error("outer_html: null element handle".to_string());
        return std::ptr::null_mut();
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.outer_html()) {
        Ok(html) => string_to_cstr(&html),
        Err(e) => {
            set_last_error(format!("outer_html: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get the tag name of an element. Caller must free with tallow_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_tag_name(el: *mut c_void) -> *mut c_char {
    if el.is_null() {
        set_last_error("tag_name: null element handle".to_string());
        return std::ptr::null_mut();
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.tag_name()) {
        Ok(name) => string_to_cstr(&name),
        Err(e) => {
            set_last_error(format!("tag_name: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get the bounding box of an element. Writes to x, y, w, h pointers.
/// Returns 0 on success, -1 on error or if element is not visible.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_bounding_box(
    el: *mut c_void,
    x: *mut f64,
    y: *mut f64,
    w: *mut f64,
    h: *mut f64,
) -> i32 {
    if el.is_null() || x.is_null() || y.is_null() || w.is_null() || h.is_null() {
        set_last_error("bounding_box: null argument".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.bounding_box()) {
        Ok(Some(bb)) => {
            unsafe {
                *x = bb.x;
                *y = bb.y;
                *w = bb.width;
                *h = bb.height;
            }
            0
        }
        Ok(None) => {
            set_last_error("bounding_box: element not visible".to_string());
            -1
        }
        Err(e) => {
            set_last_error(format!("bounding_box: {e}"));
            -1
        }
    }
}

/// Focus an element. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_focus(el: *mut c_void) -> i32 {
    if el.is_null() {
        set_last_error("focus: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.focus()) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("focus: {e}"));
            -1
        }
    }
}

/// Clear an input element's value. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_clear(el: *mut c_void) -> i32 {
    if el.is_null() {
        set_last_error("clear: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.clear()) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("clear: {e}"));
            -1
        }
    }
}

/// Scroll an element into view. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_scroll_into_view(el: *mut c_void) -> i32 {
    if el.is_null() {
        set_last_error("scroll_into_view: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.scroll_into_view()) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("scroll_into_view: {e}"));
            -1
        }
    }
}

/// Check if an element is enabled. Returns 1 if enabled, 0 if disabled, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_element_is_enabled(el: *mut c_void) -> i32 {
    if el.is_null() {
        set_last_error("is_enabled: null element handle".to_string());
        return -1;
    }
    let el_ref = unsafe { &*(el as *const ElementHandle) };
    let rt = get_runtime();
    match rt.block_on(el_ref.is_enabled()) {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(e) => {
            set_last_error(format!("is_enabled: {e}"));
            -1
        }
    }
}

// ── Batch Extraction ──────────────────────────────────────────────────────

/// Extract text from all elements matching a selector. Returns JSON array string.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_extract_all_text(
    page: *mut c_void,
    selector: *const c_char,
) -> *mut c_char {
    if page.is_null() {
        set_last_error("extract_all_text: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => {
            set_last_error("extract_all_text: null or invalid selector".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();
    match rt.block_on(page_ref.extract_all_text(sel)) {
        Ok(texts) => {
            let json = serde_json::to_string(&texts).unwrap_or_else(|_| "[]".to_string());
            string_to_cstr(&json)
        }
        Err(e) => {
            set_last_error(format!("extract_all_text: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── JavaScript Evaluation ─────────────────────────────────────────────────

/// Evaluate a JavaScript expression on the page. Returns result as string.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_evaluate(
    page: *mut c_void,
    expression: *const c_char,
) -> *mut c_char {
    if page.is_null() {
        set_last_error("evaluate: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let expr = match unsafe { cstr_to_str(expression) } {
        Some(s) => s,
        None => {
            set_last_error("evaluate: null or invalid expression".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();
    match rt.block_on(page_ref.evaluate_expression(expr)) {
        Ok(val) => string_to_cstr(&val.to_string()),
        Err(e) => {
            set_last_error(format!("evaluate: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Accessibility ─────────────────────────────────────────────────────────

/// Get the accessibility tree as a JSON string.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_accessibility_tree(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("accessibility_tree: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::accessibility::get_accessibility_tree(
        &page_ref.client,
        &page_ref.session_id,
    )) {
        Ok(tree) => {
            let json = serde_json::to_string(&tree).unwrap_or_else(|_| "[]".to_string());
            string_to_cstr(&json)
        }
        Err(e) => {
            set_last_error(format!("accessibility_tree: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── CAPTCHA Detection ─────────────────────────────────────────────────────

/// Detect CAPTCHA on the current page. Returns JSON object string or "null" if none.
/// Caller must free with tallow_free_string(). Returns null ptr on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_detect_captcha(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("detect_captcha: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(crate::browser::captcha::detect_captcha(
        &page_ref.client,
        &page_ref.session_id,
    )) {
        Ok(Some(info)) => {
            let json = format!(
                r#"{{"type":"{}","site_key":{},"selector":"{}"}}"#,
                info.captcha_type,
                info.site_key
                    .as_ref()
                    .map(|k| format!("\"{}\"", k.replace('"', "\\\"")))
                    .unwrap_or_else(|| "null".to_string()),
                info.element_selector.replace('"', "\\\""),
            );
            string_to_cstr(&json)
        }
        Ok(None) => string_to_cstr("null"),
        Err(e) => {
            set_last_error(format!("detect_captcha: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Stealth ───────────────────────────────────────────────────────────────

/// Apply a Chrome/Windows stealth profile to the page. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_apply_stealth(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("apply_stealth: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    let profile = crate::browser::stealth::StealthProfile::chrome_windows();
    match rt.block_on(page_ref.apply_stealth(&profile)) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("apply_stealth: {e}"));
            -1
        }
    }
}

// ── Frames ────────────────────────────────────────────────────────────────

/// Enter an iframe by CSS selector. Returns a new page handle scoped to the iframe.
/// Returns null on error. Free with `tallow_page_free`, NOT `tallow_browser_close`
/// (which only frees Browser handles — calling it on a Page would corrupt memory).
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_enter_iframe(
    page: *mut c_void,
    selector: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("enter_iframe: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => {
            set_last_error("enter_iframe: null or invalid selector".to_string());
            return std::ptr::null_mut();
        }
    };
    let rt = get_runtime();
    match rt.block_on(page_ref.enter_iframe(sel)) {
        Ok(iframe_page) => Box::into_raw(Box::new(iframe_page)) as *mut c_void,
        Err(e) => {
            set_last_error(format!("enter_iframe: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Resource Blocking ─────────────────────────────────────────────────────

/// Block non-essential resources (images, fonts, media). Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_block_resources(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("block_resources: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(page_ref.block_non_essential()) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("block_resources: {e}"));
            -1
        }
    }
}

// ── Cookie Consent ────────────────────────────────────────────────────────

/// Handle a cookie consent banner.
/// `strategy`: 0 = reject non-essential, 1 = accept all, 2 = dismiss.
/// Returns 1 if banner found and handled, 0 if no banner found, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_handle_cookie_consent(page: *mut c_void, strategy: i32) -> i32 {
    if page.is_null() {
        set_last_error("handle_cookie_consent: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let strat = match strategy {
        0 => CookieConsentStrategy::RejectNonEssential,
        1 => CookieConsentStrategy::AcceptAll,
        _ => CookieConsentStrategy::Dismiss,
    };
    let rt = get_runtime();
    match rt.block_on(page_ref.handle_cookie_consent(strat)) {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(e) => {
            set_last_error(format!("handle_cookie_consent: {e}"));
            -1
        }
    }
}

// ── Wait Stable ───────────────────────────────────────────────────────────

/// Wait for the page to become stable (no DOM mutations).
/// `timeout_ms`: max time to wait. `quiesce_ms`: quiet period before declaring stable.
/// Returns 0 on success, -1 on timeout/error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_wait_stable(
    page: *mut c_void,
    timeout_ms: u64,
    quiesce_ms: u64,
) -> i32 {
    if page.is_null() {
        set_last_error("wait_stable: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(page_ref.wait_for_stable(
        std::time::Duration::from_millis(timeout_ms),
        quiesce_ms,
    )) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("wait_stable: {e}"));
            -1
        }
    }
}

// ── Pagination Detection ──────────────────────────────────────────────────

/// Detect pagination on the current page. Returns JSON object or "null".
/// Caller must free with tallow_free_string(). Returns null ptr on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_detect_pagination(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("detect_pagination: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    match rt.block_on(page_ref.detect_pagination()) {
        Ok(Some(info)) => {
            let json = format!(
                r#"{{"strategy":"{}","next_url":{},"total_links":{}}}"#,
                info.strategy.replace('"', "\\\""),
                info.next_url
                    .as_ref()
                    .map(|u| format!("\"{}\"", u.replace('"', "\\\"")))
                    .unwrap_or_else(|| "null".to_string()),
                info.total_links,
            );
            string_to_cstr(&json)
        }
        Ok(None) => string_to_cstr("null"),
        Err(e) => {
            set_last_error(format!("detect_pagination: {e}"));
            std::ptr::null_mut()
        }
    }
}

// ── Console Messages (Gap 1) ──────────────────────────────────────────────

/// Get all console messages as a JSON array string.
/// Each element: `{"level":"log","text":"...","timestamp":1234567.89}`.
/// Caller must free with tallow_free_string(). Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_console_messages(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("console_messages: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    let msgs = rt.block_on(page_ref.console_messages());
    let json = serde_json::to_string(
        &msgs.iter().map(|m| {
            serde_json::json!({
                "level": m.level,
                "text": m.text,
                "timestamp": m.timestamp,
            })
        }).collect::<Vec<_>>()
    ).unwrap_or_else(|_| "[]".to_string());
    string_to_cstr(&json)
}

/// Clear all captured console messages. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_clear_console(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("clear_console: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    rt.block_on(page_ref.clear_console());
    0
}

// ── 4K Video Recording ────────────────────────────────────────────────────

/// Start recording the page as a video.
///
/// Parameters:
/// - `width`  — frame width in pixels (0 = use default 3840).
/// - `height` — frame height in pixels (0 = use default 2160).
/// - `fps`    — frames per second (0 = use default 30).
/// - `quality`— JPEG quality 1–100 (0 = use default 90).
///
/// Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_start_recording(
    page: *mut c_void,
    width: i32,
    height: i32,
    fps: i32,
    quality: i32,
) -> i32 {
    if page.is_null() {
        set_last_error("start_recording: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();

    let config = crate::browser::RecordingConfig {
        width:   if width  > 0 { width  as u32 } else { 3840 },
        height:  if height > 0 { height as u32 } else { 2160 },
        fps:     if fps    > 0 { fps    as u32 } else { 30 },
        quality: if quality > 0 { (quality as u32).min(100) } else { 90 },
        ..Default::default()
    };

    match rt.block_on(page_ref.start_recording(config)) {
        Ok(()) => 0,
        Err(e) => {
            set_last_error(format!("start_recording: {e}"));
            -1
        }
    }
}

/// Stop recording and save the video.
///
/// `output_path` — path for the output file (e.g. `"out.mp4"`).
///
/// Returns an opaque `RecordingResult` handle on success (free with
/// `tallow_recording_result_free`), or null on error.
///
/// Fields are accessed via:
/// - `tallow_recording_result_frame_count`
/// - `tallow_recording_result_duration_secs`
/// - `tallow_recording_result_file_size`
/// - `tallow_recording_result_output_path`
/// - `tallow_recording_result_resolution`
/// - `tallow_recording_result_encoding`
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_stop_recording(
    page: *mut c_void,
    output_path: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("stop_recording: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let path_str = match unsafe { cstr_to_str(output_path) } {
        Some(s) => s.to_owned(),
        None => "recording.mp4".to_string(),
    };
    let rt = get_runtime();
    let config = crate::browser::RecordingConfig::default();

    match rt.block_on(page_ref.stop_recording(&path_str, &config)) {
        Ok(result) => {
            let boxed = Box::new(result);
            Box::into_raw(boxed) as *mut c_void
        }
        Err(e) => {
            set_last_error(format!("stop_recording: {e}"));
            std::ptr::null_mut()
        }
    }
}

/// Get the frame count from a RecordingResult handle.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_frame_count(result: *const c_void) -> i64 {
    if result.is_null() {
        return -1;
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    r.frame_count as i64
}

/// Get the duration in seconds from a RecordingResult handle.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_duration_secs(result: *const c_void) -> f64 {
    if result.is_null() {
        return -1.0;
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    r.duration_secs
}

/// Get the file size in bytes from a RecordingResult handle.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_file_size(result: *const c_void) -> i64 {
    if result.is_null() {
        return -1;
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    r.file_size as i64
}

/// Get the output path from a RecordingResult handle.
/// Caller must free with tallow_free_string(). Returns null if handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_output_path(
    result: *const c_void,
) -> *mut c_char {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    string_to_cstr(&r.output_path)
}

/// Get the resolution string (e.g. `"3840x2160"`) from a RecordingResult.
/// Caller must free with tallow_free_string(). Returns null if handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_resolution(
    result: *const c_void,
) -> *mut c_char {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    string_to_cstr(&r.resolution)
}

/// Get the encoding strategy used (e.g. `"ffmpeg"`, `"avi_mjpeg"`, `"frames"`).
/// Caller must free with tallow_free_string(). Returns null if handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_encoding(
    result: *const c_void,
) -> *mut c_char {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let r = unsafe { &*(result as *const crate::browser::RecordingResult) };
    string_to_cstr(&r.encoding)
}

/// Free a RecordingResult handle. Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_recording_result_free(result: *mut c_void) {
    if !result.is_null() {
        unsafe {
            drop(Box::from_raw(
                result as *mut crate::browser::RecordingResult,
            ));
        }
    }
}

/// Query recording status without stopping.
///
/// Writes the current status to the provided output pointers:
/// - `active_out`      — 1 if recording, 0 if not
/// - `frame_count_out` — number of frames captured so far
/// - `elapsed_out`     — elapsed seconds
///
/// Returns 0 on success, -1 if the page handle is null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_recording_status(
    page: *mut c_void,
    active_out: *mut i32,
    frame_count_out: *mut i64,
    elapsed_out: *mut f64,
) -> i32 {
    if page.is_null() {
        set_last_error("recording_status: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();
    let (active, frame_count, elapsed) = rt.block_on(page_ref.recording_status());
    unsafe {
        if !active_out.is_null() {
            *active_out = if active { 1 } else { 0 };
        }
        if !frame_count_out.is_null() {
            *frame_count_out = frame_count as i64;
        }
        if !elapsed_out.is_null() {
            *elapsed_out = elapsed;
        }
    }
    0
}

// ── Additional Page wrappers (navigation, xpath, frames, throttling) ─────

/// Navigate back in history. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_go_back(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("go_back: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.go_back()) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("go_back: {e}")); -1 }
    }
}

/// Navigate forward in history. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_go_forward(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("go_forward: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.go_forward()) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("go_forward: {e}")); -1 }
    }
}

/// Wait for a selector to appear. Returns an opaque element handle, or null on timeout/error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_wait_for_selector(
    page: *mut c_void,
    selector: *const c_char,
    timeout_ms: u64,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("wait_for_selector: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => { set_last_error("wait_for_selector: invalid selector".into()); return std::ptr::null_mut(); }
    };
    let timeout = if timeout_ms == 0 { None } else { Some(std::time::Duration::from_millis(timeout_ms)) };
    match get_runtime().block_on(page_ref.wait_for_selector(sel, timeout)) {
        Ok(el) => Box::into_raw(Box::new(el)) as *mut c_void,
        Err(e) => { set_last_error(format!("wait_for_selector: {e}")); std::ptr::null_mut() }
    }
}

/// Query a single element by XPath. Returns null if not found or on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_query_xpath(
    page: *mut c_void,
    xpath: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("query_xpath: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let xp = match unsafe { cstr_to_str(xpath) } {
        Some(s) => s,
        None => { set_last_error("query_xpath: invalid xpath".into()); return std::ptr::null_mut(); }
    };
    match get_runtime().block_on(page_ref.query_xpath(xp)) {
        Ok(Some(el)) => Box::into_raw(Box::new(el)) as *mut c_void,
        Ok(None) => std::ptr::null_mut(),
        Err(e) => { set_last_error(format!("query_xpath: {e}")); std::ptr::null_mut() }
    }
}

/// Query all elements by XPath. Returns an opaque array handle (Box<Vec<*mut c_void>>).
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_query_xpath_all(
    page: *mut c_void,
    xpath: *const c_char,
) -> *mut c_void {
    if page.is_null() {
        set_last_error("query_xpath_all: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let xp = match unsafe { cstr_to_str(xpath) } {
        Some(s) => s,
        None => { set_last_error("query_xpath_all: invalid xpath".into()); return std::ptr::null_mut(); }
    };
    match get_runtime().block_on(page_ref.query_xpath_all(xp)) {
        Ok(elements) => {
            let arr: Vec<*mut c_void> = elements
                .into_iter()
                .map(|el| Box::into_raw(Box::new(el)) as *mut c_void)
                .collect();
            Box::into_raw(Box::new(arr)) as *mut c_void
        }
        Err(e) => { set_last_error(format!("query_xpath_all: {e}")); std::ptr::null_mut() }
    }
}

/// List all frames in the page. Returns a JSON-encoded C string of FrameInfo array.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_frames(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("frames: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.frames()) {
        Ok(frames) => match serde_json::to_string(&frames) {
            Ok(s) => string_to_cstr(&s),
            Err(e) => { set_last_error(format!("frames serialize: {e}")); std::ptr::null_mut() }
        },
        Err(e) => { set_last_error(format!("frames: {e}")); std::ptr::null_mut() }
    }
}

/// Extract a given attribute from all elements matching a selector.
/// Returns a JSON-encoded C string array.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_extract_all_attrs(
    page: *mut c_void,
    selector: *const c_char,
    attr: *const c_char,
) -> *mut c_char {
    if page.is_null() {
        set_last_error("extract_all_attrs: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let sel = match unsafe { cstr_to_str(selector) } {
        Some(s) => s,
        None => { set_last_error("extract_all_attrs: invalid selector".into()); return std::ptr::null_mut(); }
    };
    let at = match unsafe { cstr_to_str(attr) } {
        Some(s) => s,
        None => { set_last_error("extract_all_attrs: invalid attr".into()); return std::ptr::null_mut(); }
    };
    let attrs_slice: &[&str] = &[at];
    match get_runtime().block_on(page_ref.extract_all_attrs(sel, attrs_slice)) {
        Ok(values) => match serde_json::to_string(&values) {
            Ok(s) => string_to_cstr(&s),
            Err(e) => { set_last_error(format!("extract_all_attrs serialize: {e}")); std::ptr::null_mut() }
        },
        Err(e) => { set_last_error(format!("extract_all_attrs: {e}")); std::ptr::null_mut() }
    }
}

/// Capture a full DOM snapshot. Returns a JSON-encoded C string.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_capture_dom_snapshot(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("capture_dom_snapshot: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.capture_dom_snapshot()) {
        Ok(v) => string_to_cstr(&v.to_string()),
        Err(e) => { set_last_error(format!("capture_dom_snapshot: {e}")); std::ptr::null_mut() }
    }
}

/// Extract structured data (JSON-LD, microdata, OpenGraph). Returns a JSON-encoded C string.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_extract_structured_data(page: *mut c_void) -> *mut c_char {
    if page.is_null() {
        set_last_error("extract_structured_data: null page handle".to_string());
        return std::ptr::null_mut();
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.extract_structured_data()) {
        Ok(v) => string_to_cstr(&v.to_string()),
        Err(e) => { set_last_error(format!("extract_structured_data: {e}")); std::ptr::null_mut() }
    }
}

/// Set the download path for the page. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_set_download_path(
    page: *mut c_void,
    path: *const c_char,
) -> i32 {
    if page.is_null() {
        set_last_error("set_download_path: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let p = match unsafe { cstr_to_str(path) } {
        Some(s) => s,
        None => { set_last_error("set_download_path: invalid path".into()); return -1; }
    };
    match get_runtime().block_on(page_ref.set_download_path(p)) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("set_download_path: {e}")); -1 }
    }
}

/// Throttle network. download/upload in kbps, latency in ms. Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_throttle_network(
    page: *mut c_void,
    download_kbps: f64,
    upload_kbps: f64,
    latency_ms: f64,
) -> i32 {
    if page.is_null() {
        set_last_error("throttle_network: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.throttle_network(download_kbps, upload_kbps, latency_ms)) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("throttle_network: {e}")); -1 }
    }
}

/// Disable network throttling. Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_disable_network_throttling(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("disable_network_throttling: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.disable_network_throttling()) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("disable_network_throttling: {e}")); -1 }
    }
}

/// Send a keyboard shortcut string like "Ctrl+A" or "Ctrl+Shift+T". Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_keyboard_shortcut(
    page: *mut c_void,
    shortcut: *const c_char,
) -> i32 {
    if page.is_null() {
        set_last_error("keyboard_shortcut: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let s = match unsafe { cstr_to_str(shortcut) } {
        Some(s) => s,
        None => { set_last_error("keyboard_shortcut: invalid shortcut".into()); return -1; }
    };
    // Parse "Ctrl+Shift+Key" -> modifiers + main key
    const CTRL: u32 = 1 << 1;
    const SHIFT: u32 = 1 << 3;
    const ALT: u32 = 1 << 0;
    const META: u32 = 1 << 2;
    let mut mods = 0u32;
    let mut main_key = "";
    for part in s.split('+') {
        match part.trim() {
            "Ctrl" | "Control" => mods |= CTRL,
            "Shift" => mods |= SHIFT,
            "Alt" => mods |= ALT,
            "Meta" | "Cmd" | "Command" | "Super" => mods |= META,
            other => main_key = other,
        }
    }
    if main_key.is_empty() {
        set_last_error("keyboard_shortcut: missing main key".into());
        return -1;
    }
    match get_runtime().block_on(page_ref.keyboard_shortcut(main_key, mods)) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("keyboard_shortcut: {e}")); -1 }
    }
}

/// Scroll by pixel delta. Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_scroll_by(
    page: *mut c_void,
    dx: f64,
    dy: f64,
) -> i32 {
    if page.is_null() {
        set_last_error("scroll_by: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.scroll_by(dx, dy)) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("scroll_by: {e}")); -1 }
    }
}

/// Scroll to bottom of page. Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_scroll_to_bottom(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("scroll_to_bottom: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.scroll_to_bottom()) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("scroll_to_bottom: {e}")); -1 }
    }
}

/// Block all non-essential resources (images, fonts, media, ads). Returns 0/-1.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_block_non_essential(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("block_non_essential: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    match get_runtime().block_on(page_ref.block_non_essential()) {
        Ok(()) => 0,
        Err(e) => { set_last_error(format!("block_non_essential: {e}")); -1 }
    }
}

// ── Page Close ────────────────────────────────────────────────────────────

/// Free a page handle. Safe to call with null.
#[unsafe(no_mangle)]
pub extern "C" fn tallow_page_free(page: *mut c_void) {
    if !page.is_null() {
        unsafe {
            drop(Box::from_raw(page as *mut Page));
        }
    }
}

/// Free a string returned by Tallow FFI functions (e.g. `tallow_page_title`).
/// Safe to call with null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tallow_string_free(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            let _ = std::ffi::CString::from_raw(s);
        }
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_page_content_null_page() {
        let result = tallow_page_content(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_set_content_null_page() {
        let html = std::ffi::CString::new("<p>test</p>").unwrap();
        assert_eq!(tallow_page_set_content(std::ptr::null_mut(), html.as_ptr()), -1);
    }

    #[test]
    fn test_screenshot_null_page() {
        let result = tallow_page_screenshot(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_pdf_null_page() {
        let result = tallow_page_pdf(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_get_cookies_null_page() {
        let result = tallow_page_get_cookies(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_clear_cookies_null_page() {
        assert_eq!(tallow_page_clear_cookies(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_set_viewport_null_page() {
        assert_eq!(tallow_page_set_viewport(std::ptr::null_mut(), 1920, 1080, 1.0), -1);
    }

    #[test]
    fn test_set_user_agent_null_page() {
        let ua = std::ffi::CString::new("Mozilla/5.0").unwrap();
        assert_eq!(tallow_page_set_user_agent(std::ptr::null_mut(), ua.as_ptr()), -1);
    }

    #[test]
    fn test_set_geolocation_null_page() {
        assert_eq!(tallow_page_set_geolocation(std::ptr::null_mut(), 40.7, -74.0, 10.0), -1);
    }

    #[test]
    fn test_element_outer_html_null() {
        let result = tallow_element_outer_html(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_element_tag_name_null() {
        let result = tallow_element_tag_name(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_element_bounding_box_null() {
        let mut x = 0.0f64;
        let mut y = 0.0f64;
        let mut w = 0.0f64;
        let mut h = 0.0f64;
        assert_eq!(
            tallow_element_bounding_box(std::ptr::null_mut(), &mut x, &mut y, &mut w, &mut h),
            -1
        );
    }

    #[test]
    fn test_element_focus_null() {
        assert_eq!(tallow_element_focus(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_element_clear_null() {
        assert_eq!(tallow_element_clear(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_element_scroll_into_view_null() {
        assert_eq!(tallow_element_scroll_into_view(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_element_is_enabled_null() {
        assert_eq!(tallow_element_is_enabled(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_page_extract_all_text_null_page() {
        let sel = std::ffi::CString::new("p").unwrap();
        let result = tallow_page_extract_all_text(std::ptr::null_mut(), sel.as_ptr());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_evaluate_null_page() {
        let expr = std::ffi::CString::new("1+1").unwrap();
        let result = tallow_page_evaluate(std::ptr::null_mut(), expr.as_ptr());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_accessibility_tree_null() {
        let result = tallow_page_accessibility_tree(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_detect_captcha_null() {
        let result = tallow_page_detect_captcha(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_apply_stealth_null() {
        assert_eq!(tallow_page_apply_stealth(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_page_enter_iframe_null() {
        let sel = std::ffi::CString::new("iframe").unwrap();
        let result = tallow_page_enter_iframe(std::ptr::null_mut(), sel.as_ptr());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_block_resources_null() {
        assert_eq!(tallow_page_block_resources(std::ptr::null_mut()), -1);
    }

    #[test]
    fn test_page_handle_cookie_consent_null() {
        assert_eq!(tallow_page_handle_cookie_consent(std::ptr::null_mut(), 0), -1);
    }

    #[test]
    fn test_page_wait_stable_null() {
        assert_eq!(tallow_page_wait_stable(std::ptr::null_mut(), 5000, 500), -1);
    }

    #[test]
    fn test_page_detect_pagination_null() {
        let result = tallow_page_detect_pagination(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_page_free_null() {
        // Should not panic or crash
        tallow_page_free(std::ptr::null_mut());
    }

    // ── Gap 1: Console message FFI null-safety ───────────────────────────

    #[test]
    fn test_console_messages_null_page() {
        let result = tallow_page_console_messages(std::ptr::null_mut());
        assert!(result.is_null());
    }

    #[test]
    fn test_clear_console_null_page() {
        assert_eq!(tallow_page_clear_console(std::ptr::null_mut()), -1);
    }

    // ── Recording FFI null-safety ─────────────────────────────────────────

    #[test]
    fn test_start_recording_null_page() {
        assert_eq!(
            tallow_page_start_recording(std::ptr::null_mut(), 3840, 2160, 30, 90),
            -1
        );
    }

    #[test]
    fn test_stop_recording_null_page() {
        let path = std::ffi::CString::new("out.mp4").unwrap();
        let result = tallow_page_stop_recording(std::ptr::null_mut(), path.as_ptr());
        assert!(result.is_null());
    }

    #[test]
    fn test_recording_result_null_handle() {
        assert_eq!(tallow_recording_result_frame_count(std::ptr::null()), -1);
        assert!(
            (tallow_recording_result_duration_secs(std::ptr::null()) - (-1.0)).abs()
                < f64::EPSILON
        );
        assert_eq!(tallow_recording_result_file_size(std::ptr::null()), -1);
        assert!(tallow_recording_result_output_path(std::ptr::null()).is_null());
        assert!(tallow_recording_result_resolution(std::ptr::null()).is_null());
        assert!(tallow_recording_result_encoding(std::ptr::null()).is_null());
    }

    #[test]
    fn test_recording_result_free_null() {
        // Must not panic or crash
        tallow_recording_result_free(std::ptr::null_mut());
    }

    #[test]
    fn test_recording_status_null_page() {
        let mut active = 0i32;
        let mut count = 0i64;
        let mut elapsed = 0.0f64;
        assert_eq!(
            tallow_page_recording_status(
                std::ptr::null_mut(),
                &mut active,
                &mut count,
                &mut elapsed
            ),
            -1
        );
    }
}
