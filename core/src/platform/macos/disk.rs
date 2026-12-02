use crate::models::{CleanupResult, SystemDrive};
use std::path::PathBuf;

pub fn get_disk_smart_status(mount_point: &str) -> String {
    if mount_point.is_empty() {
        return "Unknown".to_string();
    }
    let output = std::process::Command::new("diskutil")
        .args(["info", mount_point])
        .output();

    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            if line.contains("SMART Status:") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() > 1 {
                    return parts[1].trim().to_string();
                }
            }
        }
    }
    "Unknown".to_string()
}


pub fn collect_windows_drives(system_drive: &str) -> Vec<String> {
    vec![system_drive.to_string()]
}

pub fn try_empty_native_trash(
    _app: &tauri::AppHandle,
    _id: &str,
    _targets: &[PathBuf],
) -> Option<Result<CleanupResult, String>> {
    None
}

pub fn collect_system_search_roots(targets: &mut Vec<PathBuf>) {
    targets.push(PathBuf::from("/Applications"));
}

pub fn is_root_mount(normalized: &str) -> bool {
    normalized == "/"
}

pub fn collect_extra_removable_drives(_drives: &mut Vec<SystemDrive>) {}


pub fn is_platform_pseudo_filesystem(_normalized: &str) -> bool {
    false
}

pub fn is_system_volume(mount: &str) -> bool {
    mount == "/"
}
