#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Suppress WebView2 resize/status overlays on Windows frameless windows.
    // Multiple flags combined for maximum suppression.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msSmartScreenProtection \
             --disable-gpu-compositing"
        );
    }

    tallowsync::run();
}
