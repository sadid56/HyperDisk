use crate::models::UserFolder;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tauri::Manager;

fn command_exists(cmd: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(cmd);
        fs::metadata(&candidate)
            .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
            .unwrap_or(false)
    })
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".hyperdisk-write-probe-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn resolve_install_target() -> Option<PathBuf> {
    if let Ok(appimage) = std::env::var("APPIMAGE") {
        let trimmed = appimage.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    std::env::current_exe().ok()
}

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
            let exe_path = resolve_install_target()
                .ok_or_else(|| "Failed to locate executable".to_string())?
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


pub fn get_preferred_update_format() -> &'static str {
    if std::env::var("APPIMAGE").is_ok_and(|v| !v.trim().is_empty()) {
        return "appimage";
    }
    if resolve_install_target()
        .and_then(|t| t.parent().map(is_dir_writable))
        .unwrap_or(false)
    {
        if command_exists("ar") && command_exists("tar") {
            return "deb";
        }
        return "appimage";
    }
    if command_exists("dpkg") {
        return "deb";
    }
    if command_exists("rpm") {
        return "rpm";
    }
    "appimage"
}

pub fn apply_downloaded_update_and_restart(
    app: &tauri::AppHandle,
    installer_path: &str,
) -> Result<(), String> {
    let path = Path::new(installer_path);
    let lower = installer_path.to_lowercase();
    let pid_str = std::process::id().to_string();
    let target = resolve_install_target();
    let target_writable = target
        .as_ref()
        .and_then(|t| t.parent())
        .is_some_and(is_dir_writable);
    let wait_for_exit = r#"i=0; while kill -0 "$3" 2>/dev/null && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done; "#;

    if lower.ends_with(".deb") {
        if target_writable && command_exists("ar") && command_exists("tar") {
            if let Some(ref target_path) = target {
                let target_str = target_path.to_string_lossy().to_string();
                let script = format!(
                    r#"{}TMP=$(mktemp -d /tmp/hyperdisk-deb.XXXXXX) && DATA=$(ar t "$1" | grep '^data\.tar' | head -n 1) && if [ -n "$DATA" ]; then case "$DATA" in *.gz) OPTS="-xzf";; *.xz) OPTS="-xJf";; *.zst) OPTS="--zstd -xf";; *) OPTS="-xf";; esac; if ar p "$1" "$DATA" | tar $OPTS - -C "$TMP"; then BIN="$TMP/usr/bin/hyperdisk"; if [ ! -f "$BIN" ]; then BIN=$(find "$TMP/usr/bin" -type f 2>/dev/null | head -n 1); fi; if [ -n "$BIN" ] && [ -f "$BIN" ]; then cp -f "$BIN" "$2.new" && chmod 755 "$2.new" && mv -f "$2.new" "$2"; fi; fi; fi; rm -rf "$TMP" "$1"; unset APPIMAGE APPDIR OWD ARGV0; export WEBKIT_DISABLE_DMABUF_RENDERER=1; nohup "$2" >/dev/null 2>&1 &"#,
                    wait_for_exit
                );
                std::process::Command::new("sh")
                    .args(["-c", &script, "_", installer_path, &target_str, &pid_str])
                    .spawn()
                    .map_err(|e| format!("Failed to apply user-local .deb update: {}", e))?;
                crate::request_app_exit(app);
                return Ok(());
            }
        }

        let script = format!(
            r#"{}if command -v pkexec >/dev/null 2>&1; then pkexec apt-get install -y "$1" || pkexec dpkg -i "$1"; else xdg-open "$1"; fi; rm -f "$1"; if command -v hyperdisk >/dev/null 2>&1; then nohup hyperdisk >/dev/null 2>&1 & fi"#,
            wait_for_exit
        );
        std::process::Command::new("sh")
            .args(["-c", &script, "_", installer_path, "", &pid_str])
            .spawn()
            .map_err(|e| format!("Failed to install .deb update: {}", e))?;
        crate::request_app_exit(app);
        return Ok(());
    }

    if lower.ends_with(".appimage") {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(path, perms);
        }

        if let Some(ref target_path) = target {
            let target_str = target_path.to_string_lossy().to_string();
            let script = if target_writable {
                format!(
                    r#"{}cp -f "$1" "$2.new" && chmod 755 "$2.new" && mv -f "$2.new" "$2"; rm -f "$1"; unset APPIMAGE APPDIR OWD ARGV0; export WEBKIT_DISABLE_DMABUF_RENDERER=1; nohup "$2" >/dev/null 2>&1 &"#,
                    wait_for_exit
                )
            } else {
                format!(
                    r#"{}if command -v pkexec >/dev/null 2>&1; then pkexec install -m 755 "$1" "$2"; fi; rm -f "$1"; unset APPIMAGE APPDIR OWD ARGV0; export WEBKIT_DISABLE_DMABUF_RENDERER=1; nohup "$2" >/dev/null 2>&1 &"#,
                    wait_for_exit
                )
            };
            std::process::Command::new("sh")
                .args(["-c", &script, "_", installer_path, &target_str, &pid_str])
                .spawn()
                .map_err(|e| format!("Failed to apply AppImage update: {}", e))?;
            crate::request_app_exit(app);
            return Ok(());
        }

        std::process::Command::new(path)
            .spawn()
            .map_err(|e| format!("Failed to launch updated AppImage: {}", e))?;
        crate::request_app_exit(app);
        return Ok(());
    }

    if lower.ends_with(".rpm") {
        let script = format!(
            r#"{}if command -v pkexec >/dev/null 2>&1; then pkexec dnf install -y "$1" || pkexec rpm -Uvh "$1"; else xdg-open "$1"; fi; rm -f "$1"; if command -v hyperdisk >/dev/null 2>&1; then nohup hyperdisk >/dev/null 2>&1 & fi"#,
            wait_for_exit
        );
        std::process::Command::new("sh")
            .args(["-c", &script, "_", installer_path, "", &pid_str])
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
