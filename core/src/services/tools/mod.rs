pub mod apps_safety;
pub mod cleanup;
pub mod duplicates;
pub mod heavy_folders;
pub mod large_files;
pub mod search;
#[cfg(test)]
mod tests;

pub use apps_safety::{
    find_running_processes_for_app, get_app_remove_safety, get_installed_apps,
};
pub use crate::platform::linux_cleanup::is_protected_cache_name as is_linux_protected_cache_name;
pub use crate::platform::macos_cleanup::is_protected_cache_name as is_macos_protected_cache_name;
pub use cleanup::{
    collect_cleanup_targets_with_env, discover_browser_caches, get_cleanup_details,
    get_cleanup_suggestions, is_installer_file, is_older_than_hours, is_tree_older_than_hours,
    is_windows_thumbcache_file, perform_system_cleanup, remove_linux_trash_item, CleanupEnv,
};
pub use duplicates::{get_duplicate_files, get_duplicate_files_in, normalize_filename};
pub use heavy_folders::scan_dev_bloat;
pub use large_files::{get_large_files, get_large_files_in};
pub use search::search_system_directory;

use crate::models::CleanupResult;
use crate::services::disk::get_dir_size_parallel;
use crate::services::scanner::file_physical_size;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

pub(super) const MAX_FILE_SCAN_DEPTH: u32 = 16;
const PROGRESS_THROTTLE_MS: u64 = 80;
pub(super) const DETAILS_LIMIT: usize = 100;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupProgressPayload {
    pub id: String,
    pub current: usize,
    pub total: usize,
    pub percent: u8,
    pub current_item: String,
}

pub fn emit_cleanup_progress(
    app: &tauri::AppHandle,
    id: &str,
    current: usize,
    total: usize,
    current_item: &str,
) {
    let percent = current
        .saturating_mul(100)
        .checked_div(total)
        .map_or(100, |v| v.min(100)) as u8;
    let _ = app.emit(
        "cleanup-progress",
        CleanupProgressPayload {
            id: id.to_string(),
            current,
            total,
            percent,
            current_item: current_item.to_string(),
        },
    );
}

pub fn measure_path_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        0
    } else if meta.is_dir() {
        get_dir_size_parallel(path)
    } else {
        file_physical_size(path, &meta)
    }
}

pub fn safe_remove_path(path: &Path) -> Result<u64, String> {
    let path_str = path.to_string_lossy();
    if crate::services::trash::is_protected_system_path(&path_str) {
        return Err(format!("Refusing to delete protected path: {}", path_str));
    }

    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Failed to inspect {}: {}", path_str, e))?;

    if meta.file_type().is_symlink() {
        crate::platform::remove_symlink_path(path)?;
        return Ok(0);
    }

    if meta.is_dir() {
        let size = get_dir_size_parallel(path);
        fs::remove_dir_all(path)
            .map_err(|e| format!("Failed to remove directory {}: {}", path_str, e))?;
        Ok(size)
    } else {
        let size = file_physical_size(path, &meta);
        fs::remove_file(path)
            .map_err(|e| format!("Failed to remove file {}: {}", path_str, e))?;
        Ok(size)
    }
}

pub(super) fn delete_items_with_progress<F>(
    app: &tauri::AppHandle,
    id: &str,
    items: Vec<PathBuf>,
    mut remover: F,
) -> CleanupResult
where
    F: FnMut(&Path) -> Result<u64, String>,
{
    let total = items.len();
    if total == 0 {
        emit_cleanup_progress(app, id, 0, 0, "");
        return CleanupResult {
            deleted_count: 0,
            skipped_count: 0,
            freed_bytes: 0,
        };
    }

    let mut deleted_count = 0usize;
    let mut skipped_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut last_emit = Instant::now();

    emit_cleanup_progress(app, id, 0, total, "");
    for (idx, p) in items.into_iter().enumerate() {
        match remover(&p) {
            Ok(bytes) => {
                deleted_count += 1;
                freed_bytes = freed_bytes.saturating_add(bytes);
            }
            Err(err) => {
                skipped_count += 1;
                eprintln!("[HyperDisk Cleanup] Skipped {}: {}", p.display(), err);
            }
        }

        let is_last = idx + 1 == total;
        if is_last || last_emit.elapsed() >= Duration::from_millis(PROGRESS_THROTTLE_MS) {
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            emit_cleanup_progress(app, id, idx + 1, total, &name);
            last_emit = Instant::now();
        }
    }

    CleanupResult {
        deleted_count,
        skipped_count,
        freed_bytes,
    }
}

pub fn delete_paths_with_progress(
    app: &tauri::AppHandle,
    id: &str,
    items: Vec<PathBuf>,
) -> CleanupResult {
    delete_items_with_progress(app, id, items, safe_remove_path)
}

pub(super) struct ScannedFileMeta {
    pub name: String,
    pub path: PathBuf,
    pub physical_size: u64,
    pub logical_size: u64,
}

pub(super) fn collect_scanned_files(
    app: &tauri::AppHandle,
    target_path: Option<&str>,
) -> Vec<ScannedFileMeta> {
    let mut raw_files = Vec::new();
    let targets: Vec<PathBuf> = if let Some(custom) = target_path {
        let p = PathBuf::from(custom);
        if p.exists() && p.is_dir() {
            vec![p]
        } else {
            Vec::new()
        }
    } else if crate::services::disk::has_full_disk_access() {
        let home = app.path().home_dir().ok().or_else(dirs::home_dir);
        let mut seen = std::collections::HashSet::new();
        vec![
            app.path().download_dir(),
            app.path().document_dir(),
            app.path().desktop_dir(),
            app.path().video_dir(),
            app.path().picture_dir(),
            app.path().audio_dir(),
        ]
        .into_iter()
        .flatten()
        .filter(|p| {
            p.exists()
                && p.is_dir()
                && home.as_ref().is_none_or(|h| p != h)
                && seen.insert(p.clone())
        })
        .collect()
    } else {
        Vec::new()
    };

    for path in targets {
        collect_files_in_dir(&path, 0, &mut raw_files);
    }

    raw_files
        .into_iter()
        .map(|(name, path, physical_size, logical_size)| ScannedFileMeta {
            name,
            path,
            physical_size,
            logical_size,
        })
        .collect()
}

pub(super) fn collect_files_in_dir(
    path: &Path,
    depth: u32,
    files: &mut Vec<(String, PathBuf, u64, u64)>,
) {
    if depth > MAX_FILE_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };

    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }

        let p = entry.path();
        if ft.is_dir() {
            if let Ok(meta) = entry.metadata() {
                if crate::platform::should_skip_special_entry(&meta) {
                    continue;
                }
            }
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.starts_with('.')
                    || name == "Library"
                    || name == "node_modules"
                    || name.ends_with(".app")
                    || crate::platform::should_skip_child_dir(path, name)
                {
                    continue;
                }
            }
            collect_files_in_dir(&p, depth + 1, files);
        } else if ft.is_file() {
            if let Ok(meta) = entry.metadata() {
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let size = file_physical_size(&p, &meta);
                files.push((name, p, size, meta.len()));
            }
        }
    }
}
