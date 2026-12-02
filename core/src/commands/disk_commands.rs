use crate::models::{
    CleanupResult, CleanupSuggestion, DevBloatItem, DirectoryEntry, DiskSpaceInfo, DuplicateGroup,
    InstalledApp, LargeFile, PagedCleanupDetails, RemoveSafetyReport, SystemDrive, UserFolder,
};
use crate::services::{
    get_app_remove_safety, get_cleanup_details, get_cleanup_suggestions, get_disk_space,
    get_duplicate_files_in, get_installed_apps, get_large_files_in, get_system_drives,
    get_user_folders, list_directory_entries, perform_system_cleanup, scan_dev_bloat,
    search_system_directory,
};

#[tauri::command]
pub async fn execute_system_cleanup(app: tauri::AppHandle, id: String) -> Result<CleanupResult, String> {
    tokio::task::spawn_blocking(move || {
        perform_system_cleanup(&app, id)
    })
    .await
    .map_err(|e| format!("Tokio task join error: {}", e))?
}

#[tauri::command]
pub async fn fetch_cleanup_details(
    app: tauri::AppHandle,
    id: String,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<PagedCleanupDetails, String> {
    let page_offset = offset.unwrap_or(0);
    let page_limit = limit.unwrap_or(10).max(1);
    tokio::task::spawn_blocking(move || get_cleanup_details(&app, &id, page_offset, page_limit))
        .await
        .map_err(|e| format!("Tokio task join error: {}", e))
}

#[tauri::command]
pub async fn search_system(app: tauri::AppHandle, query: String) -> Result<Vec<DirectoryEntry>, String> {
    tokio::task::spawn_blocking(move || search_system_directory(&app, &query))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_disk_info(target_path: String) -> Option<DiskSpaceInfo> {
    get_disk_space(&target_path)
}

#[tauri::command]
pub fn fetch_system_drives() -> Vec<SystemDrive> {
    get_system_drives()
}

#[tauri::command]
pub async fn fetch_user_folders(app: tauri::AppHandle) -> Result<Vec<UserFolder>, String> {
    tokio::task::spawn_blocking(move || {
        get_user_folders(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_folder_size(path: String) -> Result<u64, String> {
    if crate::platform::should_skip_size_check(&path) {
        return Ok(0);
    }

    tokio::task::spawn_blocking(move || {
        crate::services::get_dir_size_parallel(std::path::Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_large_files(
    app: tauri::AppHandle,
    target_path: Option<String>,
    min_size_bytes: Option<u64>,
) -> Result<Vec<LargeFile>, String> {
    tokio::task::spawn_blocking(move || {
        get_large_files_in(&app, target_path.as_deref(), min_size_bytes)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_cleanup_suggestions(app: tauri::AppHandle) -> Result<Vec<CleanupSuggestion>, String> {
    tokio::task::spawn_blocking(move || {
        get_cleanup_suggestions(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_duplicate_files(
    app: tauri::AppHandle,
    target_path: Option<String>,
) -> Result<Vec<DuplicateGroup>, String> {
    tokio::task::spawn_blocking(move || {
        get_duplicate_files_in(&app, target_path.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_installed_apps(app: tauri::AppHandle) -> Result<Vec<InstalledApp>, String> {
    tokio::task::spawn_blocking(move || get_installed_apps(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_dev_bloat(target_path: Option<String>) -> Result<Vec<DevBloatItem>, String> {
    tokio::task::spawn_blocking(move || scan_dev_bloat(target_path.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_app_remove_safety(
    paths: Vec<String>,
    app_name: String,
    bundle_id: String,
) -> Result<RemoveSafetyReport, String> {
    tokio::task::spawn_blocking(move || get_app_remove_safety(paths, app_name, bundle_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fetch_directory_entries(target_path: String) -> Result<Vec<DirectoryEntry>, String> {
    list_directory_entries(&target_path)
}

#[tauri::command]
pub fn get_home_folder() -> Result<String, String> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "Could not determine home directory".to_string())
}
