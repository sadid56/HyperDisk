use std::fs;
use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(target_os = "macos")]
use macos as os;
#[cfg(target_os = "windows")]
use windows as os;

#[path = "macos/cleanup.rs"]
pub mod macos_cleanup;
#[path = "windows/cleanup.rs"]
pub mod windows_cleanup;
#[path = "linux/cleanup.rs"]
pub mod linux_cleanup;

pub fn has_full_disk_access() -> bool {
    os::has_full_disk_access()
}

pub fn request_full_disk_access(app: &tauri::AppHandle) -> Result<(), String> {
    os::request_full_disk_access(app)
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    os::open_in_terminal(dir_path)
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    os::reveal_in_folder(target_path)
}

pub fn get_disk_smart_status(mount_point: &str) -> String {
    os::get_disk_smart_status(mount_point)
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<crate::models::UserFolder> {
    os::get_user_folders(app)
}

pub fn is_dir_size_parallel_excluded(path_str: &str) -> bool {
    os::is_dir_size_parallel_excluded(path_str)
}

pub fn is_tcc_protected_folder(path: &str) -> bool {
    os::is_tcc_protected_folder(path)
}

pub fn should_skip_size_check(path: &str) -> bool {
    os::should_skip_size_check(path)
}

pub fn toggle_autostart(app_name: &str, enabled: bool) -> Result<(), String> {
    os::toggle_autostart(app_name, enabled)
}

// ─── Scanner & Filesystem Abstractions ───────────────────────────────────────

pub fn set_low_thread_priority() {
    os::set_low_thread_priority();
}

pub fn file_physical_size(path: &Path, meta: &fs::Metadata) -> u64 {
    os::file_physical_size(path, meta)
}

pub fn should_skip_child_dir(parent_dir: &Path, entry_name: &str) -> bool {
    os::should_skip_child_dir(parent_dir, entry_name)
}

pub fn should_skip_special_entry(meta: &fs::Metadata) -> bool {
    os::should_skip_special_entry(meta)
}

pub fn dir_device_id(path: &Path) -> Option<u64> {
    os::dir_device_id(path)
}

pub fn is_same_device(path: &Path, root_dev: Option<u64>) -> bool {
    os::is_same_device(path, root_dev)
}

pub fn try_hardlink_id(path: &Path, meta: &fs::Metadata) -> Option<(u64, u64)> {
    os::try_hardlink_id(path, meta)
}

pub fn format_joined_path(parts: Vec<String>) -> String {
    os::format_joined_path(parts)
}

pub fn try_read_dir_bulk(
    dir_path: &Path,
    seen: &crate::services::scanner::SeenInodes,
) -> Option<crate::services::scanner::RawDirEntries> {
    os::try_read_dir_bulk(dir_path, seen)
}

pub fn try_read_dir_size_only_bulk(
    dir_path: &Path,
    seen: &crate::services::scanner::SeenInodes,
) -> Option<(u64, Vec<PathBuf>, usize)> {
    os::try_read_dir_size_only_bulk(dir_path, seen)
}

// ─── Cleanup, Search, Disk, Notifications & Tray Abstractions ────────────────

pub fn remove_symlink_path(path: &Path) -> Result<(), String> {
    os::remove_symlink_path(path)
}

pub fn collect_windows_drives(system_drive: &str) -> Vec<String> {
    os::collect_windows_drives(system_drive)
}

pub fn try_empty_native_trash(
    app: &tauri::AppHandle,
    id: &str,
    targets: &[PathBuf],
) -> Option<Result<crate::models::CleanupResult, String>> {
    os::try_empty_native_trash(app, id, targets)
}

pub fn collect_system_search_roots(targets: &mut Vec<PathBuf>) {
    os::collect_system_search_roots(targets);
}

pub fn is_root_mount(normalized: &str) -> bool {
    os::is_root_mount(normalized)
}

pub fn collect_extra_removable_drives(drives: &mut Vec<crate::models::SystemDrive>) {
    os::collect_extra_removable_drives(drives);
}

pub fn send_notification(summary: &str, body: &str) {
    os::send_notification(summary, body);
}

pub fn configure_tray_icon(
    tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    os::configure_tray_icon(tray_builder, app)
}

pub fn collect_installed_apps(app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    os::collect_installed_apps(app)
}

pub fn check_app_remove_safety(
    paths: &[String],
    app_name: &str,
    bundle_id: &str,
) -> crate::models::RemoveSafetyReport {
    os::check_app_remove_safety(paths, app_name, bundle_id)
}

pub fn apply_downloaded_update_and_restart(
    app: &tauri::AppHandle,
    installer_path: &str,
) -> Result<(), String> {
    let path = Path::new(installer_path);
    if !path.is_file() {
        return Err("Downloaded update package not found.".to_string());
    }
    os::apply_downloaded_update_and_restart(app, installer_path)
}

pub fn get_preferred_update_format() -> &'static str {
    os::get_preferred_update_format()
}

pub fn init_process_env() {
    os::init_process_env();
}

pub fn is_platform_pseudo_filesystem(normalized: &str) -> bool {
    os::is_platform_pseudo_filesystem(normalized)
}

pub fn is_system_volume(mount: &str) -> bool {
    os::is_system_volume(mount)
}

/// Encodes raw bytes to standard base64 without adding an external crate.
#[allow(dead_code)]
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Returns the shared per-OS temp cache directory for extracted 64x64 PNG app icons.
#[allow(dead_code)]
pub fn app_icon_cache_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("hyperdisk_app_icons");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
