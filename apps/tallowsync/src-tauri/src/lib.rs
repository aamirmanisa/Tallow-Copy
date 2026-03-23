use tauri::Manager;
use tauri_specta::{collect_commands, Builder};

mod commands;
mod progress;
mod tray;

pub fn run() {
    let builder = Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::filesystem::list_directory,
            commands::filesystem::create_directory,
            commands::filesystem::delete_files,
            commands::filesystem::rename_file,
            commands::filesystem::get_file_info,
            commands::filesystem::get_drives,
            commands::copy::copy_files,
            commands::copy::fast_copy,
            commands::sync::delta_sync,
            commands::crypto::encrypt_file,
            commands::crypto::decrypt_file,
            commands::crypto::hash_file,
            commands::crypto::encrypt_directory,
            commands::crypto::decrypt_directory,
            commands::system::speed_test,
            commands::system::get_app_version,
        ]);

    #[cfg(debug_assertions)]
    builder
        .export(
            specta_typescript::Typescript::default(),
            "../src/bindings.ts",
        )
        .expect("Failed to export TypeScript bindings");

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);

            // System tray with Show/Pause/Quit menu
            tray::setup_tray(app)?;

            // Hide to tray on window close (instead of quitting)
            let app_handle = app.handle().clone();
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.hide();
                        }
                    }
                });
            }

            #[cfg(debug_assertions)]
            {
                let window = app.get_webview_window("main").unwrap();
                window.open_devtools();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running TallowSync");
}
