use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};

/// Global pause state for sync operations (future use).
pub static SYNC_PAUSED: AtomicBool = AtomicBool::new(false);

pub fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "Show Tallow", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause All Syncs", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &quit])?;

    // Load 32px icon for crisp tray display
    let icon_bytes = include_bytes!("../icons/icon_32.png");
    let img = image::load_from_memory(icon_bytes).expect("decode tray icon");
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let tray_icon = tauri::image::Image::new_owned(rgba.into_raw(), w, h);

    TrayIconBuilder::new()
        .icon(tray_icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Tallow")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "pause" => {
                let prev = SYNC_PAUSED.fetch_xor(true, Ordering::SeqCst);
                // Toggle label text would require menu item reference; for now just flip state
                let _ = prev; // future: update menu label
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}
