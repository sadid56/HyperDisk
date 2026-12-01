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
