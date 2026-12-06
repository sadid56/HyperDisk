use crate::models::UserFolder;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    true
}

pub fn request_full_disk_access(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    let target = Path::new(dir_path);
    if !target.is_dir() {
        return Err(format!("Directory does not exist: {}", dir_path));
    }
    std::process::Command::new("cmd")
        .args(["/c", "start", "", "cmd", "/k"])
        .current_dir(target)
        .spawn()
        .map_err(|e| format!("Failed to open terminal: {}", e))?;
    Ok(())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    std::process::Command::new("explorer")
        .args(["/select,", target_path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn should_skip_size_check(_path: &str) -> bool {
    false
}

pub fn is_dir_size_parallel_excluded(_path_str: &str) -> bool {
    false
}

pub fn is_tcc_protected_folder(_path: &str) -> bool {
    false
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();
    let program_files = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    standard_paths.push(("Applications".to_string(), program_files));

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
    let exe_path = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned();

    if enabled {
        std::process::Command::new("reg")
            .args([
                "add",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "/v",
                app_name,
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\" --tray", exe_path),
                "/f",
            ])
            .output()
            .map_err(|e| e.to_string())?;
    } else {
        std::process::Command::new("reg")
            .args([
                "delete",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "/v",
                app_name,
                "/f",
            ])
            .output()
            .map_err(|e| e.to_string())?;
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
    if let Ok(exe) = std::env::current_exe() {
        let lower = exe.to_string_lossy().to_lowercase();
        if lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\") {
            return "msi";
        }
    }
    "exe"
}

pub fn apply_downloaded_update_and_restart(
    app: &tauri::AppHandle,
    installer_path: &str,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    let path = Path::new(installer_path);
    let lower = installer_path.to_lowercase();
    let pid = std::process::id();
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {}", e))?;
    let exe_str = current_exe.to_string_lossy().to_string();

    let install_cmd = if lower.ends_with(".msi") {
        format!(
            "start \"\" /wait msiexec /i \"{}\" /passive /norestart",
            installer_path
        )
    } else {
        format!("start \"\" /wait \"{}\" /S", installer_path)
    };

    let bat_body = format!(
        "@echo off\r\n\
setlocal\r\n\
set \"COUNT=0\"\r\n\
:waitloop\r\n\
tasklist /FI \"PID eq {pid}\" 2>nul | find \"{pid}\" >nul\r\n\
if not errorlevel 1 (\r\n\
  if %COUNT% LSS 30 (\r\n\
    set /a COUNT+=1\r\n\
    ping 127.0.0.1 -n 2 >nul\r\n\
    goto waitloop\r\n\
  )\r\n\
)\r\n\
{install_cmd}\r\n\
ping 127.0.0.1 -n 2 >nul\r\n\
del /f /q \"{installer_path}\" >nul 2>&1\r\n\
if exist \"{exe_str}\" (\r\n\
  start \"\" \"{exe_str}\"\r\n\
) else if exist \"%LOCALAPPDATA%\\HyperDisk\\HyperDisk.exe\" (\r\n\
  start \"\" \"%LOCALAPPDATA%\\HyperDisk\\HyperDisk.exe\"\r\n\
) else if exist \"%ProgramFiles%\\HyperDisk\\HyperDisk.exe\" (\r\n\
  start \"\" \"%ProgramFiles%\\HyperDisk\\HyperDisk.exe\"\r\n\
)\r\n\
del /f /q \"%~f0\" >nul 2>&1\r\n",
        pid = pid,
        install_cmd = install_cmd,
        installer_path = installer_path,
        exe_str = exe_str,
    );

    let bat_path = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("apply_update.bat");
    std::fs::write(&bat_path, bat_body)
        .map_err(|e| format!("Failed to write Windows update script: {}", e))?;

    std::process::Command::new("cmd")
        .args(["/C", "call", &bat_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|e| format!("Failed to launch Windows updater: {}", e))?;

    crate::request_app_exit(app);
    Ok(())
}

pub fn init_process_env() {}
