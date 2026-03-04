//! Browser automation runtime wrappers.
//!
//! Provides `extern "C"` functions wrapping the async browser module
//! for use by compiled Nixe binaries. Each function uses the global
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
use crate::browser::page::{Page, WaitUntil};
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
/// Returns null on error (call nixe_last_error() for details).
#[unsafe(no_mangle)]
pub extern "C" fn nixe_browser_launch(headless: i32) -> *mut c_void {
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
pub extern "C" fn nixe_browser_close(handle: *mut c_void) {
    if handle.is_null() {
        return;
    }
    // Dropping the BrowserHandle drops BrowserProcess, which kills the child
    unsafe {
        drop(Box::from_raw(handle as *mut BrowserHandle));
    }
}

/// Create a new page (tab) in the browser. Returns an opaque page handle.
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_browser_new_page(handle: *mut c_void) -> *mut c_void {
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
pub extern "C" fn nixe_page_goto(page: *mut c_void, url: *const c_char) -> i32 {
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

    match rt.block_on(page_ref.navigate(url_str, WaitUntil::Load)) {
        Ok(_) => 0,
        Err(e) => {
            set_last_error(format!("goto: {e}"));
            -1
        }
    }
}

/// Get the page title. Returns a C string (caller must free) or null on error.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_page_title(page: *mut c_void) -> *mut c_char {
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
pub extern "C" fn nixe_page_url(page: *mut c_void) -> *mut c_char {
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
pub extern "C" fn nixe_page_reload(page: *mut c_void) -> i32 {
    if page.is_null() {
        set_last_error("reload: null page handle".to_string());
        return -1;
    }
    let page_ref = unsafe { &*(page as *const Page) };
    let rt = get_runtime();

    match rt.block_on(page_ref.reload(WaitUntil::Load)) {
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
pub extern "C" fn nixe_page_query_selector(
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
/// Returns null on error. Use nixe_array_len/nixe_array_get to iterate.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_page_query_selector_all(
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

/// Get the text content of an element. Caller must free with nixe_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_element_text(el: *mut c_void) -> *mut c_char {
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

/// Get the inner HTML of an element. Caller must free with nixe_free_string().
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_element_inner_html(el: *mut c_void) -> *mut c_char {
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

/// Get an attribute value from an element. Caller must free with nixe_free_string().
/// Returns null if the attribute doesn't exist or on error.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_element_attribute(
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
pub extern "C" fn nixe_element_click(el: *mut c_void) -> i32 {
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
pub extern "C" fn nixe_element_type_text(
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
pub extern "C" fn nixe_element_free(el: *mut c_void) {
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
pub extern "C" fn nixe_array_len(arr: *mut c_void) -> i32 {
    if arr.is_null() {
        return -1;
    }
    let vec = unsafe { &*(arr as *const Vec<*mut c_void>) };
    vec.len() as i32
}

/// Get an element at index from an array. Does NOT remove it.
/// Returns null if index is out of bounds or array is null.
#[unsafe(no_mangle)]
pub extern "C" fn nixe_array_get(arr: *mut c_void, index: i32) -> *mut c_void {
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
pub extern "C" fn nixe_array_free(arr: *mut c_void) {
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
