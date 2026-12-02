use crate::models::UserFolder;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    true
}

pub fn request_full_disk_access(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    if let Ok(env_term) = std::env::var("TERMINAL") {
        if !env_term.trim().is_empty() {
            if let Ok(status) = std::process::Command::new(&env_term)
                .current_dir(dir_path)
                .status()
            {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }

    if let Ok(status) = std::process::Command::new("xdg-terminal-exec")
        .current_dir(dir_path)
        .status()
    {
        if status.success() {
            return Ok(());
        }
    }

    if std::process::Command::new("sensible-terminal")
        .current_dir(dir_path)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }

    if std::process::Command::new("x-terminal-emulator")
        .current_dir(dir_path)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }

    let fallback_terminals = [
        "ptyxis",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "alacritty",
        "kitty",
        "foot",
        "terminator",
        "tilix",
        "xterm",
    ];

    for term in fallback_terminals.iter() {
        if std::process::Command::new(term)
            .current_dir(dir_path)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }

    Err("Failed to open terminal: Could not launch system terminal emulator".to_string())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    let path = Path::new(target_path);
    let dir = if path.is_dir() {
        target_path
    } else {
        path.parent()
            .map(|p| p.to_str().unwrap_or("."))
            .unwrap_or(".")
    };

    std::process::Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}


pub fn should_skip_size_check(_path: &str) -> bool {
    false
}

pub fn is_dir_size_parallel_excluded(path_str: &str) -> bool {
    matches!(path_str, "/proc" | "/sys" | "/dev" | "/run")
}

pub fn is_tcc_protected_folder(_path: &str) -> bool {
    false
}


pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();

    if let Ok(p) = app.path().document_dir() {
        standard_paths.push(("Documents".to_string(), p));
    }
    if let Ok(p) = app.path().download_dir() {
        standard_paths.push(("Downloads".to_string(), p));
    }
    if let Ok(p) = app.path().desktop_dir() {
        standard_paths.push(("Desktop".to_string(), p));
    }
    if let Ok(p) = app.path().picture_dir() {
        standard_paths.push(("Pictures".to_string(), p));
    }
    if let Ok(p) = app.path().video_dir() {
        standard_paths.push(("Movies".to_string(), p));
    }
    if let Ok(p) = app.path().audio_dir() {
        standard_paths.push(("Music".to_string(), p));
    }

    crate::services::disk::assemble_user_folders(standard_paths)
}

pub fn toggle_autostart(app_name: &str, enabled: bool) -> Result<(), String> {
    if let Some(home) = dirs::home_dir() {
        let autostart_dir = home.join(".config/autostart");
        let desktop_path = autostart_dir.join(format!("{}.desktop", app_name.to_lowercase()));

        if enabled {
            if !autostart_dir.exists() {
                fs::create_dir_all(&autostart_dir).map_err(|e| e.to_string())?;
            }
            let exe_path = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();

            let desktop_content = format!(
                r#"[Desktop Entry]
Type=Application
Version=1.0
Name={}
Comment={} startup launcher
Exec="{}" --tray
Icon={}
Terminal=false
StartupNotify=false"#,
                app_name,
                app_name,
                exe_path,
                app_name.to_lowercase()
            );
            fs::write(&desktop_path, desktop_content).map_err(|e| e.to_string())?;
        } else if desktop_path.exists() {
            fs::remove_file(desktop_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}


pub fn send_notification(summary: &str, body: &str) {
    let _ = notify_rust::Notification::new()
        .summary(summary)
        .body(body)
        .show();
}

pub fn configure_tray_icon(
    tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    _app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    let tray_icon = tauri::include_image!("icons/tray-icon.png");
    tray_builder.icon(tray_icon)
}


pub fn apply_downloaded_update_and_restart(
    app: &tauri::AppHandle,
    installer_path: &str,
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let path = Path::new(installer_path);
    let lower = installer_path.to_lowercase();

    if lower.ends_with(".appimage") {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(path, perms);
        }
        if let Ok(appimage_env) = std::env::var("APPIMAGE") {
            let target = PathBuf::from(&appimage_env);
            if target.parent().is_some_and(|p| p.exists()) {
                let backup = target.with_extension("AppImage.bak");
                let _ = fs::rename(&target, &backup);
                if fs::copy(path, &target).is_ok() {
                    if let Ok(meta) = fs::metadata(&target) {
                        let mut perms = meta.permissions();
                        perms.set_mode(0o755);
                        let _ = fs::set_permissions(&target, perms);
                    }
                    let _ = fs::remove_file(&backup);
                    std::process::Command::new(&target)
                        .spawn()
                        .map_err(|e| format!("Failed to relaunch AppImage: {}", e))?;
                    crate::request_app_exit(app);
                    return Ok(());
                } else {
                    let _ = fs::rename(&backup, &target);
                }
            }
        }
        std::process::Command::new(path)
            .spawn()
            .map_err(|e| format!("Failed to launch updated AppImage: {}", e))?;
        crate::request_app_exit(app);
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
        crate::request_app_exit(app);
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
        crate::request_app_exit(app);
        return Ok(());
    }

    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("Failed to open update package: {}", e))?;
    crate::request_app_exit(app);
    Ok(())
}

pub fn init_process_env() {
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
}
