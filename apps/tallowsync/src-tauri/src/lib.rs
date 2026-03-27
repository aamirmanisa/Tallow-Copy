use tauri::Manager;
use tauri_specta::{collect_commands, Builder};

mod commands;
mod progress;
mod tray;

pub fn run() {
    let builder = Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            // Filesystem
            commands::filesystem::list_directory,
            commands::filesystem::create_directory,
            commands::filesystem::delete_files,
            commands::filesystem::rename_file,
            commands::filesystem::get_file_info,
            commands::filesystem::get_drives,
            // Copy
            commands::copy::copy_files,
            commands::copy::fast_copy,
            // Sync
            commands::sync::delta_sync,
            // Crypto / Vault
            commands::crypto::encrypt_file,
            commands::crypto::decrypt_file,
            commands::crypto::hash_file,
            commands::crypto::encrypt_directory,
            commands::crypto::decrypt_directory,
            // System
            commands::system::speed_test,
            commands::system::get_app_version,
            // Network transfer
            commands::network::generate_code,
            commands::network::lan_discover,
            commands::network::quic_send,
            commands::network::quic_receive,
            commands::network::relay_send,
            commands::network::relay_receive,
            // Cloud storage
            commands::cloud::cloud_providers,
            commands::cloud::cloud_s3_list,
            commands::cloud::cloud_s3_upload,
            commands::cloud::cloud_s3_download,
            commands::cloud::cloud_s3_delete,
            commands::cloud::cloud_gcs_list,
            commands::cloud::cloud_gcs_upload,
            commands::cloud::cloud_gcs_download,
            commands::cloud::cloud_azure_list,
            commands::cloud::cloud_azure_upload,
            commands::cloud::cloud_azure_download,
            // Security / Audit
            commands::security::validate_file_type,
            commands::security::av_scan,
            commands::security::audit_log,
            commands::security::audit_verify,
            commands::security::audit_export,
            commands::security::schedule_create,
            commands::security::schedule_check,
            commands::security::key_rotation_check,
            commands::security::key_rotate,
            commands::security::erasure_encode,
            commands::security::compress_file,
            commands::security::block_sync,
            commands::security::twoway_sync,
            commands::security::checkpoint_save,
            commands::security::checkpoint_load,
            commands::security::checkpoint_delete,
            // Transfer manager
            commands::transfers::transfer_create,
            commands::transfers::transfer_update,
            commands::transfers::transfer_complete,
            commands::transfers::transfer_fail,
            commands::transfers::transfer_remove,
            commands::transfers::transfer_list,
            commands::transfers::transfer_clear_done,
            // Device identity & browser sharing
            commands::identity::get_device_identity,
            commands::identity::rename_device,
            commands::identity::discover_peers_with_identity,
            commands::identity::start_browser_share,
            commands::identity::generate_share_qr,
            commands::identity::start_live_dashboard,
            commands::identity::spake2_verify,
            // OAuth2
            commands::oauth::oauth_connect,
            commands::oauth::oauth_status,
            commands::oauth::oauth_list_connected,
            commands::oauth::oauth_disconnect,
            commands::oauth::oauth_refresh,
            commands::oauth::oauth_get_token,
            // Direct LAN transfer
            commands::lan::lan_send_direct,
            commands::lan::lan_receive_direct,
            commands::lan::lan_send_directory,
            // Real LAN scan
            commands::lan_scan::lan_scan_real,
            // Relay connection (Tallow relay network)
            commands::relay::relay_connect,
            commands::relay::relay_disconnect,
            commands::relay::relay_send_message,
            commands::relay::relay_status,
            commands::relay::relay_list_servers,
            commands::relay::relay_derive_room_id,
            // Chat
            commands::chat::chat_send,
            commands::chat::chat_history,
        ]);

    #[cfg(debug_assertions)]
    {
        let ts_config = specta_typescript::Typescript::default()
            .bigint(specta_typescript::BigIntExportBehavior::Number);
        builder
            .export(ts_config, "../src/bindings.ts")
            .expect("Failed to export TypeScript bindings");
    }

    tauri::Builder::default()
        // .plugin(tauri_plugin_updater::Builder::new().build()) // Enable when update endpoint is configured
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);

            // System tray with Show/Pause/Quit menu
            tray::setup_tray(app)?;

            // Fix blurry taskbar icon (Tauri bug #14596: only reads first ICO entry)
            // Set window icon at runtime with 256px image — Windows picks best size
            if let Some(window) = app.get_webview_window("main") {
                let icon_bytes = include_bytes!("../icons/icon_256.png");
                let img = image::load_from_memory(icon_bytes).expect("decode window icon");
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let icon = tauri::image::Image::new_owned(rgba.into_raw(), w, h);
                let _ = window.set_icon(icon);
            }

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

            // On Windows frameless: suppress WebView2 resize dimension popup.
            // The popup is from Chromium's "window size" status indicator.
            // We hide it by covering it with CSS and disabling status bar via JS.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval(r#"
                    (function(){
                        // Hide any Chromium status bar / resize tooltip overlay
                        var s = document.createElement('style');
                        s.textContent = `
                            /* Suppress WebView2 resize tooltip */
                            ::-webkit-scrollbar-corner { display: none !important; }
                            body::after { content: none !important; }
                        `;
                        document.head.appendChild(s);

                        // Monitor and kill any popup/tooltip overlays that appear
                        var observer = new MutationObserver(function(mutations) {
                            mutations.forEach(function(m) {
                                m.addedNodes.forEach(function(n) {
                                    if (n.nodeType === 1 && n.tagName === 'DIV') {
                                        var st = window.getComputedStyle(n);
                                        if (st.position === 'fixed' && st.zIndex > 9000 &&
                                            n.textContent && n.textContent.match(/^\d+\s*[x×]\s*\d+$/)) {
                                            n.style.display = 'none';
                                        }
                                    }
                                });
                            });
                        });
                        observer.observe(document.documentElement, { childList: true, subtree: true });
                    })();
                "#);
            }

            #[cfg(debug_assertions)]
            {
                let window = app.get_webview_window("main").unwrap();
                window.open_devtools();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tallow");
}
