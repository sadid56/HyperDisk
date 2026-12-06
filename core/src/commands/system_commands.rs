use crate::services::trash;
use crate::services::monitor::{MonitorState, MonitorSettings};
use serde::Serialize;
use std::io::Write;
use tauri::{Emitter, Manager, State};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadProgress {
    pub downloaded: u64,
    pub total: u64,
    pub percent: u8,
}

#[tauri::command]
pub fn check_is_protected_path(target_path: String) -> bool {
    trash::is_protected_system_path(&target_path)
}

#[tauri::command]
pub fn check_full_disk_access() -> bool {
    crate::services::has_full_disk_access()
}

#[tauri::command]
pub fn request_full_disk_access(app: tauri::AppHandle) -> Result<(), String> {
    crate::platform::request_full_disk_access(&app)
}

#[tauri::command]
pub fn apply_background_settings(
    state: State<'_, MonitorState>,
    settings: MonitorSettings,
) -> Result<(), String> {
    {
        let mut monitor_settings = state.settings.lock().unwrap_or_else(|e| e.into_inner());
        *monitor_settings = settings.clone();
    }

    // Set autostart registry/plist/desktop shortcut
    crate::platform::toggle_autostart("HyperDisk", settings.auto_start)?;

    Ok(())
}

#[tauri::command]
pub async fn download_release_update(
    app: tauri::AppHandle,
    url: String,
    file_name: String,
) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS release downloads are allowed.".to_string());
    }

    let safe_name = std::path::Path::new(&file_name)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("hyperdisk-update.bin")
        .to_string();

    let cache_base = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let update_dir = cache_base.join("hyperdisk-update");
    std::fs::create_dir_all(&update_dir).map_err(|e| format!("Failed to prepare update dir: {}", e))?;
    let dest_path = update_dir.join(&safe_name);
    let tmp_path = update_dir.join(format!("{}.part", safe_name));

    let client = reqwest::Client::builder()
        .user_agent("HyperDisk-Updater/1.0")
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {}", e))?;

    let mut response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Failed to download update: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Download failed with status {}", response.status()));
    }

    let total = response.content_length().unwrap_or(0);
    let mut file =
        std::fs::File::create(&tmp_path).map_err(|e| format!("Failed to create file: {}", e))?;

    let mut downloaded: u64 = 0;
    let mut last_percent: u8 = 0;
    let _ = app.emit(
        "update-download-progress",
        UpdateDownloadProgress {
            downloaded: 0,
            total,
            percent: 0,
        },
    );

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Download interrupted: {}", e))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Failed to write update chunk: {}", e))?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        let percent = downloaded
            .saturating_mul(100)
            .checked_div(total)
            .unwrap_or(0)
            .min(100) as u8;
        if percent != last_percent || total == 0 {
            last_percent = percent;
            let _ = app.emit(
                "update-download-progress",
                UpdateDownloadProgress {
                    downloaded,
                    total,
                    percent,
                },
            );
        }
    }

    file.flush()
        .map_err(|e| format!("Failed to flush downloaded file: {}", e))?;
    drop(file);

    if dest_path.exists() {
        let _ = std::fs::remove_file(&dest_path);
    }
    std::fs::rename(&tmp_path, &dest_path)
        .map_err(|e| format!("Failed to finalize update file: {}", e))?;

    let _ = app.emit(
        "update-download-progress",
        UpdateDownloadProgress {
            downloaded,
            total: total.max(downloaded),
            percent: 100,
        },
    );

    Ok(dest_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn apply_downloaded_update_and_restart(
    app: tauri::AppHandle,
    installer_path: String,
) -> Result<(), String> {
    crate::platform::apply_downloaded_update_and_restart(&app, &installer_path)
}

#[tauri::command]
pub fn get_preferred_update_format() -> String {
    crate::platform::get_preferred_update_format().to_string()
}
