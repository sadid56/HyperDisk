use crate::models::{FileNode, ScanErrorPayload};
use crate::services::{ScanCache, Scanner};
use std::path::Path;
use std::thread;
use tauri::Emitter;

#[tauri::command]
pub async fn scan_folder(
    app: tauri::AppHandle,
    cache: tauri::State<'_, ScanCache>,
    target_path: String,
) -> Result<Vec<FileNode>, String> {
    let session = cache.begin_scan(None);
    tokio::task::spawn_blocking(move || {
        let mut scanner = Scanner::new();
        scanner.scan(&target_path, Some(&app), &session)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn scan_folder_live(
    app: tauri::AppHandle,
    cache: tauri::State<'_, ScanCache>,
    target_path: String,
    scan_id: String,
) -> Result<(), String> {
    let session = cache.begin_scan(Some(scan_id.clone()));
    thread::spawn(move || {
        let mut scanner = Scanner::new();
        if let Err(err) = scanner.scan_stream(&target_path, &app, &session, scan_id.clone()) {
            let _ = app.emit(
                "scan-error",
                ScanErrorPayload {
                    scan_id,
                    message: err,
                },
            );
        }
    });

    Ok(())
}

#[tauri::command]
pub fn pause_active_scan(cache: tauri::State<'_, ScanCache>, scan_id: String) {
    cache.pause_active_scan(&scan_id);
}

#[tauri::command]
pub fn resume_active_scan(cache: tauri::State<'_, ScanCache>, scan_id: String) {
    cache.resume_active_scan(&scan_id);
}

#[tauri::command]
pub fn cancel_active_scan(cache: tauri::State<'_, ScanCache>, scan_id: String) {
    cache.cancel_active_scan(&scan_id);
}

#[tauri::command]
pub fn resolve_node_path(cache: tauri::State<'_, ScanCache>, node_id: usize) -> Option<String> {
    cache.get_path(node_id)
}

#[tauri::command]
pub async fn scan_directory_shallow(
    cache: tauri::State<'_, ScanCache>,
    target_path: String,
    parent_id: usize,
    scan_id: String,
) -> Result<Vec<FileNode>, String> {
    let session = cache
        .session(&scan_id)
        .ok_or_else(|| "Scan has been replaced".to_string())?;

    if let Some(children) = session.load_cached_children(Path::new(&target_path), parent_id)? {
        return Ok(children);
    }

    tokio::task::spawn_blocking(move || {
        let mut scanner = Scanner::new();
        scanner.scan_subtree_into_cache(&target_path, parent_id, &session)
    })
    .await
    .map_err(|e| e.to_string())?
}
