use crate::models::CleanupResult;
use crate::services::{trash, ScanCache};

#[tauri::command]
pub async fn delete_target_item(
    cache: tauri::State<'_, ScanCache>,
    target_path: String,
) -> Result<(), String> {
    let res = tokio::task::spawn_blocking(move || trash::delete_item(&target_path))
        .await
        .map_err(|e| format!("Tokio task join error: {}", e))?;
    if res.is_ok() {
        cache.invalidate_tree();
    }
    res
}

#[tauri::command]
pub async fn delete_item_permanently(
    app: tauri::AppHandle,
    cache: tauri::State<'_, ScanCache>,
    target_path: String,
) -> Result<(), String> {
    if crate::services::trash::is_protected_system_path(&target_path) {
        return Err("Cannot delete system directory permanently".to_string());
    }
    let res = tokio::task::spawn_blocking(move || {
        let path = std::path::Path::new(&target_path);
        let meta = std::fs::symlink_metadata(path)
            .map_err(|e| format!("Target path does not exist or cannot be inspected: {}", e))?;
        let item_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if meta.file_type().is_symlink() {
            crate::services::tools::emit_cleanup_progress(&app, &target_path, 0, 1, &item_name);
            crate::services::tools::safe_remove_path(path)?;
            crate::services::tools::emit_cleanup_progress(&app, &target_path, 1, 1, &item_name);
            Ok(())
        } else if meta.is_dir() {
            let mut children = Vec::new();
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.filter_map(Result::ok) {
                    children.push(entry.path());
                }
            }
            if !children.is_empty() {
                crate::services::tools::delete_paths_with_progress(&app, &target_path, children);
            } else {
                crate::services::tools::emit_cleanup_progress(&app, &target_path, 0, 1, &item_name);
            }
            if path.exists() {
                crate::services::tools::safe_remove_path(path)?;
            }
            crate::services::tools::emit_cleanup_progress(&app, &target_path, 1, 1, &item_name);
            Ok(())
        } else {
            crate::services::tools::emit_cleanup_progress(&app, &target_path, 0, 1, &item_name);
            crate::services::tools::safe_remove_path(path)?;
            crate::services::tools::emit_cleanup_progress(&app, &target_path, 1, 1, &item_name);
            Ok(())
        }
    })
    .await
    .map_err(|e| format!("Tokio task join error: {}", e))?;

    if res.is_ok() {
        cache.invalidate_tree();
    }
    res
}

#[tauri::command]
pub fn reveal_target_item(target_path: String) -> Result<(), String> {
    trash::reveal_in_folder(&target_path)
}

#[tauri::command]
pub fn open_in_terminal(target_path: String) -> Result<(), String> {
    let dir_path = {
        let p = std::path::Path::new(&target_path);
        if p.is_dir() {
            target_path.clone()
        } else {
            p.parent()
                .map(|pp| pp.to_string_lossy().to_string())
                .unwrap_or(target_path.clone())
        }
    };

    crate::platform::open_in_terminal(&dir_path)
}

#[tauri::command]
pub async fn delete_targets_bulk(
    cache: tauri::State<'_, ScanCache>,
    paths: Vec<String>,
    permanent: bool,
) -> Result<CleanupResult, String> {
    let res = tokio::task::spawn_blocking(move || remove_paths(paths, permanent))
        .await
        .map_err(|error| error.to_string())?;
    if res.deleted_count > 0 {
        cache.invalidate_tree();
    }
    Ok(res)
}

#[tauri::command]
pub async fn remove_app_items(
    cache: tauri::State<'_, ScanCache>,
    paths: Vec<String>,
    app_name: String,
    bundle_id: String,
    permanent: bool,
) -> Result<CleanupResult, String> {
    let result = tokio::task::spawn_blocking(move || {
        let report = crate::services::get_app_remove_safety(paths.clone(), app_name, bundle_id);
        if report.blocked {
            return Err(report.block_reasons.join("\n"));
        }
        Ok(remove_paths(paths, permanent))
    })
    .await
    .map_err(|error| error.to_string())?;
    let result = result?;
    if result.deleted_count > 0 {
        cache.invalidate_tree();
    }
    Ok(result)
}

fn remove_paths(paths: Vec<String>, permanent: bool) -> CleanupResult {
    let mut deleted_count = 0usize;
    let mut skipped_count = 0usize;
    let mut freed_bytes = 0u64;

    for target_path in paths {
        if trash::is_protected_system_path(&target_path) {
            skipped_count += 1;
            continue;
        }
        let p = std::path::Path::new(&target_path);
        let result = if permanent {
            crate::services::tools::safe_remove_path(p)
        } else {
            trash::delete_item(&target_path).map(|_| 0)
        };

        if let Ok(bytes) = result {
            deleted_count += 1;
            freed_bytes += bytes;
        } else {
            skipped_count += 1;
        }
    }

    CleanupResult {
        freed_bytes,
        deleted_count,
        skipped_count,
    }
}

#[derive(serde::Deserialize)]
pub struct DuplicateRemoval {
    keeper: String,
    copies: Vec<String>,
}

fn verified_duplicate(keeper: &std::path::Path, copy: &std::path::Path) -> std::io::Result<bool> {
    use std::fs::{self, File};
    use std::io::Read;

    let original = fs::symlink_metadata(keeper)?;
    let candidate = fs::symlink_metadata(copy)?;
    if !original.is_file()
        || !candidate.is_file()
        || original.len() != candidate.len()
        || same_file::is_same_file(keeper, copy)?
    {
        return Ok(false);
    }

    let mut left = File::open(keeper)?;
    let mut right = File::open(copy)?;
    let mut a = [0u8; 32768];
    let mut b = [0u8; 32768];
    let mut remaining = original.len();
    while remaining > 0 {
        let count = remaining.min(a.len() as u64) as usize;
        left.read_exact(&mut a[..count])?;
        right.read_exact(&mut b[..count])?;
        if a[..count] != b[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }

    for (path, before, file) in [(keeper, original, left), (copy, candidate, right)] {
        let now = fs::symlink_metadata(path)?;
        if !now.is_file()
            || before.len() != now.len()
            || before.modified()? != now.modified()?
            || same_file::Handle::from_file(file)? != same_file::Handle::from_path(path)?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

#[tauri::command]
pub async fn remove_verified_duplicates(
    cache: tauri::State<'_, ScanCache>,
    groups: Vec<DuplicateRemoval>,
    permanent: bool,
) -> Result<CleanupResult, String> {
    let result = tokio::task::spawn_blocking(move || {
        let mut result = CleanupResult {
            deleted_count: 0,
            skipped_count: 0,
            freed_bytes: 0,
        };
        for group in groups {
            for path in group.copies {
                if !verified_duplicate(group.keeper.as_ref(), path.as_ref()).unwrap_or(false) {
                    result.skipped_count += 1;
                    continue;
                }
                let item = remove_paths(vec![path], permanent);
                result.deleted_count += item.deleted_count;
                result.skipped_count += item.skipped_count;
                result.freed_bytes += item.freed_bytes;
            }
        }
        result
    })
    .await
    .map_err(|error| error.to_string())?;
    if result.deleted_count > 0 {
        cache.invalidate_tree();
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_removal_requires_a_distinct_unchanged_copy() {
        let dir =
            std::env::temp_dir().join(format!("hyperdisk-duplicate-review-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let keeper = dir.join("keeper");
        let copy = dir.join("copy");
        std::fs::write(&keeper, b"same").unwrap();
        std::fs::write(&copy, b"same").unwrap();
        assert!(verified_duplicate(&keeper, &copy).unwrap());
        assert!(!verified_duplicate(&keeper, &keeper).unwrap());
        std::fs::write(&copy, b"edit").unwrap();
        assert!(!verified_duplicate(&keeper, &copy).unwrap());
        std::fs::remove_file(&keeper).unwrap();
        assert!(verified_duplicate(&keeper, &copy).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
