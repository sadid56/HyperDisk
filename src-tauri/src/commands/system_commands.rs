use crate::services::trash;
use crate::services::monitor::{MonitorState, MonitorSettings};
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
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
        let percent = if total > 0 {
            ((downloaded.saturating_mul(100)) / total).min(100) as u8
        } else {
            0
        };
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
    let path = PathBuf::from(&installer_path);
    if !path.is_file() {
        return Err("Downloaded update package not found.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let lower = installer_path.to_lowercase();
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to locate current executable: {}", e))?;
        let exe_str = current_exe.to_string_lossy().to_string();

        let bat_body = if lower.ends_with(".msi") {
            format!(
                "@echo off\r\nping 127.0.0.1 -n 2 >nul\r\nmsiexec /i \"{}\" /passive\r\nstart \"\" \"{}\"\r\n",
                installer_path, exe_str
            )
        } else {
            format!(
                "@echo off\r\nping 127.0.0.1 -n 2 >nul\r\n\"{}\" /S\r\nstart \"\" \"{}\"\r\n",
                installer_path, exe_str
            )
        };

        let bat_path = path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("apply_update.bat");
        std::fs::write(&bat_path, bat_body)
            .map_err(|e| format!("Failed to write Windows update script: {}", e))?;

        std::process::Command::new("cmd")
            .args(["/C", &bat_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch Windows updater: {}", e))?;

        crate::request_app_exit(&app);
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        let lower = installer_path.to_lowercase();
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to locate current executable: {}", e))?;
        let target_app = current_exe
            .ancestors()
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/Applications/HyperDisk.app"));

        let target_app_str = target_app.to_string_lossy().to_string();
        let script = if lower.ends_with(".dmg") {
            r#"sleep 1; MNT=$(mktemp -d /tmp/hyperdisk-dmg.XXXXXX); hdiutil attach -nobrowse -quiet -mountpoint "$MNT" "$1"; SRC=$(find "$MNT" -maxdepth 2 -name '*.app' | head -n 1); if [ -n "$SRC" ]; then rm -rf "$2" && cp -R "$SRC" "$2" && xattr -cr "$2" 2>/dev/null || true; fi; hdiutil detach -quiet "$MNT" || true; rm -rf "$MNT"; open -n "$2""#
        } else {
            r#"sleep 1; EXT=$(mktemp -d /tmp/hyperdisk-tar.XXXXXX); tar -xzf "$1" -C "$EXT"; SRC=$(find "$EXT" -maxdepth 3 -name '*.app' | head -n 1); if [ -n "$SRC" ]; then rm -rf "$2" && cp -R "$SRC" "$2" && xattr -cr "$2" 2>/dev/null || true; fi; rm -rf "$EXT"; open -n "$2""#
        };

        std::process::Command::new("sh")
            .args(["-c", script, "_", &installer_path, &target_app_str])
            .spawn()
            .map_err(|e| format!("Failed to launch macOS updater: {}", e))?;

        crate::request_app_exit(&app);
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let lower = installer_path.to_lowercase();

        if lower.ends_with(".appimage") {
            if let Ok(meta) = std::fs::metadata(&path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(&path, perms);
            }
            if let Ok(appimage_env) = std::env::var("APPIMAGE") {
                let target = PathBuf::from(&appimage_env);
                if target.parent().is_some_and(|p| p.exists()) {
                    let backup = target.with_extension("AppImage.bak");
                    let _ = std::fs::rename(&target, &backup);
                    if std::fs::copy(&path, &target).is_ok() {
                        if let Ok(meta) = std::fs::metadata(&target) {
                            let mut perms = meta.permissions();
                            perms.set_mode(0o755);
                            let _ = std::fs::set_permissions(&target, perms);
                        }
                        let _ = std::fs::remove_file(&backup);
                        std::process::Command::new(&target)
                            .spawn()
                            .map_err(|e| format!("Failed to relaunch AppImage: {}", e))?;
                        crate::request_app_exit(&app);
                        return Ok(());
                    } else {
                        let _ = std::fs::rename(&backup, &target);
                    }
                }
            }
            std::process::Command::new(&path)
                .spawn()
                .map_err(|e| format!("Failed to launch updated AppImage: {}", e))?;
            crate::request_app_exit(&app);
            return Ok(());
        }

        if lower.ends_with(".deb") {
            let cmd = format!(
                "if command -v pkexec >/dev/null 2>&1; then pkexec apt-get install -y \"{}\" || pkexec dpkg -i \"{}\"; else xdg-open \"{}\"; fi && (command -v hyperdisk >/dev/null 2>&1 && nohup hyperdisk >/dev/null 2>&1 &)",
                installer_path, installer_path, installer_path
            );
            std::process::Command::new("sh")
                .args(["-c", &cmd])
                .spawn()
                .map_err(|e| format!("Failed to install .deb update: {}", e))?;
            crate::request_app_exit(&app);
            return Ok(());
        }

        if lower.ends_with(".rpm") {
            let cmd = format!(
                "if command -v pkexec >/dev/null 2>&1; then pkexec dnf install -y \"{}\" || pkexec rpm -Uvh \"{}\"; else xdg-open \"{}\"; fi && (command -v hyperdisk >/dev/null 2>&1 && nohup hyperdisk >/dev/null 2>&1 &)",
                installer_path, installer_path, installer_path
            );
            std::process::Command::new("sh")
                .args(["-c", &cmd])
                .spawn()
                .map_err(|e| format!("Failed to install .rpm update: {}", e))?;
            crate::request_app_exit(&app);
            return Ok(());
        }

        std::process::Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open update package: {}", e))?;
        crate::request_app_exit(&app);
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err("Unsupported platform for automatic update installation.".to_string())
}
