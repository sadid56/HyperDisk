pub mod commands;
pub mod models;
pub mod services;
pub mod platform;

pub use models::FileNode;
pub use services::ScanCache;

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WebviewWindowBuilder};

struct TrayExitAllowed(AtomicBool);

pub fn request_app_exit(app: &tauri::AppHandle) {
    app.state::<TrayExitAllowed>()
        .0
        .store(true, Ordering::Relaxed);
    app.exit(0);
}

fn show_or_recreate_main_window(app: &tauri::AppHandle, route: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(target_route) = route {
            let _ = app.emit("tray-navigate", target_route);
        }
        return;
    }

    if let Some(win_cfg) = app.config().app.windows.first() {
        if let Ok(builder) = WebviewWindowBuilder::from_config(app, win_cfg) {
            if let Ok(window) = builder.build() {
                let _ = window.show();
                let _ = window.set_focus();
                if let Some(target_route) = route {
                    let app_clone = app.clone();
                    let route_owned = target_route.to_string();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(tokio::time::Duration::from_millis(350)).await;
                        let _ = app_clone.emit("tray-navigate", route_owned);
                    });
                }
            }
        }
    }
}

fn format_primary_disk_status() -> String {
    let drives = crate::services::get_system_drives();
    let primary = drives
        .iter()
        .find(|d| d.mount_point == "/" || d.mount_point.to_lowercase().starts_with("c:"))
        .or_else(|| drives.first());

    if let Some(drive) = primary {
        if drive.total_space > 0 {
            let used = drive.total_space.saturating_sub(drive.available_space);
            let used_pct = (used as f64 / drive.total_space as f64) * 100.0;
            let free_gb = drive.available_space as f64 / 1_000_000_000.0;
            let name = if drive.name.is_empty() { "Primary Disk" } else { &drive.name };
            return format!("{} · {:.1} GB Free ({:.0}% Used)", name, free_gb, used_pct);
        }
    }
    "Disk status unavailable".to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ScanCache::new())
        .manage(crate::services::monitor::MonitorState::new())
        .manage(TrayExitAllowed(AtomicBool::new(false)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let disk_status_item = MenuItem::with_id(app, "disk_status", format_primary_disk_status(), false, None::<&str>)?;
            let sep_top = PredefinedMenuItem::separator(app)?;
            let show_item = MenuItem::with_id(app, "show", "Show HyperDisk", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let sep_bottom = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit HyperDisk", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &disk_status_item,
                    &sep_top,
                    &show_item,
                    &settings_item,
                    &sep_bottom,
                    &quit_item,
                ],
            )?;

            let tray_builder = crate::platform::configure_tray_icon(TrayIconBuilder::new(), app);

            let _tray = tray_builder
                .menu(&tray_menu)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_or_recreate_main_window(tray.app_handle(), None);
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        show_or_recreate_main_window(app, None);
                    }
                    "settings" => {
                        show_or_recreate_main_window(app, Some("/settings"));
                    }
                    "quit" => {
                        app.state::<TrayExitAllowed>()
                            .0
                            .store(true, Ordering::Relaxed);
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // If launched from OS autostart (--tray), destroy the initial WebView window
            // so the app sleeps in the tray under ~20 MB until the user opens it.
            if std::env::args().any(|arg| arg == "--tray" || arg == "--minimized") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.destroy();
                }
            }

            // Initialize background monitoring loop
            let app_handle = app.handle().clone();
            let disk_status_handle = disk_status_item.clone();

            tauri::async_runtime::spawn(async move {
                // Initial sleep to let app startup settle
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                loop {
                    let _ = disk_status_handle.set_text(format_primary_disk_status());

                    let state = app_handle.state::<crate::services::monitor::MonitorState>();
                    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();

                    if settings.disk_monitor {
                        let _ = crate::services::monitor::run_disk_space_check(&app_handle).await;
                    }

                    // Poll every 5 minutes
                    tokio::time::sleep(tokio::time::Duration::from_secs(300)).await;
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let app = window.app_handle();
                let state = app.state::<crate::services::monitor::MonitorState>();
                let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if settings.system_tray {
                    // Allow the WebView window to close and release its memory (~200+ MB)
                    // while keeping the lightweight Rust tray monitor alive.
                    app.state::<ScanCache>().clear();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::scan_folder,
            commands::scan_folder_live,
            commands::pause_active_scan,
            commands::resume_active_scan,
            commands::cancel_active_scan,
            commands::scan_directory_shallow,
            commands::resolve_node_path,
            commands::get_disk_info,
            commands::fetch_system_drives,
            commands::fetch_user_folders,
            commands::fetch_folder_size,
            commands::fetch_large_files,
            commands::fetch_cleanup_suggestions,
            commands::fetch_duplicate_files,
            commands::fetch_installed_apps,
            commands::fetch_dev_bloat,
            commands::check_app_remove_safety,
            commands::execute_system_cleanup,
            commands::fetch_cleanup_details,
            commands::search_system,
            commands::fetch_directory_entries,
            commands::get_home_folder,
            commands::delete_target_item,
            commands::delete_item_permanently,
            commands::delete_targets_bulk,
            commands::remove_app_items,
            commands::remove_verified_duplicates,
            commands::reveal_target_item,
            commands::check_is_protected_path,
            commands::check_full_disk_access,
            commands::request_full_disk_access,
            commands::open_in_terminal,
            commands::apply_background_settings,
            commands::download_release_update,
            commands::apply_downloaded_update_and_restart,
            commands::get_preferred_update_format
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| match event {
            tauri::RunEvent::ExitRequested { api, .. } => {
                let allow_exit = app_handle
                    .state::<TrayExitAllowed>()
                    .0
                    .load(Ordering::Relaxed);
                if !allow_exit {
                    let state = app_handle.state::<crate::services::monitor::MonitorState>();
                    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if settings.system_tray {
                        api.prevent_exit();
                    }
                }
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } if !has_visible_windows => {
                show_or_recreate_main_window(app_handle, None);
            }
            _ => {}
        });
}
