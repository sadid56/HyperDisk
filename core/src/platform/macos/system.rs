use crate::models::UserFolder;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    let path = Path::new("/Library/Application Support/com.apple.TCC/TCC.db");
    match fs::File::open(path) {
        Ok(_) => true,
        Err(err) => err.kind() != std::io::ErrorKind::PermissionDenied,
    }
}

pub fn request_full_disk_access(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-a", "Terminal", dir_path])
        .spawn()
        .map_err(|e| format!("Failed to open Terminal: {}", e))?;
    Ok(())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-R", target_path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}


pub fn is_dir_size_parallel_excluded(path_str: &str) -> bool {
    matches!(path_str, "/System/Volumes" | "/Volumes" | "/dev" | "/.vol")
}

pub fn should_skip_size_check(path: &str) -> bool {
    let path_buf = PathBuf::from(path);
    if let Some(home_path) = dirs::home_dir() {
        let path_buf = path_buf.canonicalize().unwrap_or(path_buf);
        let home_path = home_path.canonicalize().unwrap_or(home_path);

        let library_dir = home_path.join("Library");
        let library_dir = library_dir.canonicalize().unwrap_or(library_dir);
        if path_buf.starts_with(&library_dir) || path_buf == library_dir {
            return true;
        }
    }
    !has_full_disk_access() && is_tcc_protected_folder(path)
}

pub fn is_tcc_protected_folder(path: &str) -> bool {
    let path_buf = PathBuf::from(path);
    if let Ok(home) = std::env::var("HOME") {
        let home_path = PathBuf::from(home);
        let protected_subdirs = [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Movies",
            "Music",
            "Library",
        ];
        protected_subdirs.iter().any(|subdir| {
            let p = home_path.join(subdir);
            path_buf.starts_with(&p) || path_buf == p
        })
    } else {
        false
    }
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();
    standard_paths.push(("Applications".to_string(), PathBuf::from("/Applications")));

    let has_fda = has_full_disk_access();
    if has_fda {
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
    } else if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        for (label, dir_name) in &[
            ("Documents", "Documents"),
            ("Downloads", "Downloads"),
            ("Desktop", "Desktop"),
            ("Pictures", "Pictures"),
            ("Movies", "Movies"),
            ("Music", "Music"),
        ] {
            let p = home.join(dir_name);
            if p.exists() && p.is_dir() {
                standard_paths.push((label.to_string(), p));
            }
        }
    }

    crate::services::disk::assemble_user_folders(standard_paths)
}

pub fn toggle_autostart(app_name: &str, enabled: bool) -> Result<(), String> {
    if let Some(home) = dirs::home_dir() {
        let plist_dir = home.join("Library/LaunchAgents");
        let plist_path = plist_dir.join(format!("com.{}.app.plist", app_name.to_lowercase()));

        if enabled {
            if !plist_dir.exists() {
                fs::create_dir_all(&plist_dir).map_err(|e| e.to_string())?;
            }
            let exe_path = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();

            let plist_content = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.{}.app</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--tray</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>"#,
                app_name.to_lowercase(),
                exe_path
            );
            fs::write(&plist_path, plist_content).map_err(|e| e.to_string())?;
        } else if plist_path.exists() {
            fs::remove_file(plist_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}


#[cfg(debug_assertions)]
fn escape_applescript(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn send_notification(summary: &str, body: &str) {
    #[cfg(debug_assertions)]
    {
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            escape_applescript(body),
            escape_applescript(summary)
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output();
    }

    #[cfg(not(debug_assertions))]
    {
        let _ = notify_rust::set_application("com.hyperdisk");
        let _ = notify_rust::Notification::new()
            .summary(summary)
            .body(body)
            .show();
    }
}

pub fn configure_tray_icon(
    tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    _app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    let tray_icon = tauri::include_image!("icons/tray-icon.png");
    tray_builder.icon_templated(tray_icon)
}

pub fn apply_downloaded_update_and_restart(
    app: &tauri::AppHandle,
    installer_path: &str,
) -> Result<(), String> {
    let lower = installer_path.to_lowercase();
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {}", e))?;
    let target_app = current_exe
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/Applications/HyperDisk.app"));

    let target_app_str = target_app.to_string_lossy().to_string();
    let pid_str = std::process::id().to_string();
    let finalize = concat!(
        r#"xattr -cr "$2" 2>/dev/null || true; "#,
        r#"if ! codesign -dv "$2" 2>&1 | grep -q "Authority=Developer ID"; then "#,
        r#"codesign --force --deep --sign - "$2" 2>/dev/null || true; "#,
        r#"tccutil reset SystemPolicyAllFiles com.hyperdisk 2>/dev/null || true; "#,
        r#"fi; "#,
    );
    let wait_for_exit = r#"i=0; while kill -0 "$3" 2>/dev/null && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done; "#;
    let script = if lower.ends_with(".dmg") {
        format!(
            r#"{}MNT=$(mktemp -d /tmp/hyperdisk-dmg.XXXXXX); hdiutil attach -nobrowse -quiet -mountpoint "$MNT" "$1"; SRC=$(find "$MNT" -maxdepth 2 -name '*.app' | head -n 1); if [ -n "$SRC" ]; then rm -rf "$2" && cp -R "$SRC" "$2" && {}true; fi; hdiutil detach -quiet "$MNT" || true; rm -rf "$MNT"; open "$2""#,
            wait_for_exit, finalize
        )
    } else {
        format!(
            r#"{}EXT=$(mktemp -d /tmp/hyperdisk-tar.XXXXXX); tar -xzf "$1" -C "$EXT"; SRC=$(find "$EXT" -maxdepth 3 -name '*.app' | head -n 1); if [ -n "$SRC" ]; then rm -rf "$2" && cp -R "$SRC" "$2" && {}true; fi; rm -rf "$EXT"; open "$2""#,
            wait_for_exit, finalize
        )
    };

    std::process::Command::new("sh")
        .args(["-c", &script, "_", installer_path, &target_app_str, &pid_str])
        .spawn()
        .map_err(|e| format!("Failed to launch macOS updater: {}", e))?;

    crate::request_app_exit(app);
    Ok(())
}

pub fn get_preferred_update_format() -> &'static str {
    "tar.gz"
}

pub fn init_process_env() {}
