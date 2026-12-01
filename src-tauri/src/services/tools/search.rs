use crate::models::DirectoryEntry;
use crate::services::scanner::file_physical_size;
use std::fs;
use std::path::Path;
use tauri::Manager;

const SEARCH_RESULT_LIMIT: usize = 20;

pub fn search_system_directory(app: &tauri::AppHandle, query: &str) -> Vec<DirectoryEntry> {
    let mut matches = Vec::new();
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return matches;
    }

    let home = app
        .path()
        .home_dir()
        .ok()
        .or_else(dirs::home_dir)
        .filter(|p| !p.as_os_str().is_empty() && p.is_absolute());
    let has_fda = crate::services::disk::has_full_disk_access();
    let mut targets = Vec::new();

    if has_fda {
        for dir in [
            app.path().download_dir(),
            app.path().document_dir(),
            app.path().desktop_dir(),
            app.path().picture_dir(),
            app.path().video_dir(),
            app.path().audio_dir(),
        ]
        .into_iter()
        .flatten()
        {
            if home.as_ref().is_none_or(|h| &dir != h) && !targets.contains(&dir) {
                targets.push(dir);
            }
        }
    }

    if let Some(ref h) = home {
        if let Ok(entries) = fs::read_dir(h) {
            for entry in entries.filter_map(Result::ok) {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() || !ft.is_dir() {
                    continue;
                }
                let path = entry.path();
                if let Some(name_str) = path.file_name().and_then(|n| n.to_str()) {
                    if !name_str.starts_with('.')
                        && name_str != "Library"
                        && name_str != "Pictures"
                        && name_str != "Movies"
                        && name_str != "Music"
                        && name_str != "Downloads"
                        && name_str != "Documents"
                        && name_str != "Desktop"
                    {
                        targets.push(path);
                    }
                }
            }
        }
    }

    crate::platform::collect_system_search_roots(&mut targets);

    for root in targets {
        if root.exists() && root.is_dir() {
            search_in_path_recursive(&root, &q, &mut matches, 0);
            if matches.len() >= SEARCH_RESULT_LIMIT * 2 {
                break;
            }
        }
    }

    // Rank exact / prefix filename matches before substring matches
    matches.sort_by(|a, b| {
        let al = a.name.to_lowercase();
        let bl = b.name.to_lowercase();
        let rank_a = if al == q { 0 } else if al.starts_with(&q) { 1 } else { 2 };
        let rank_b = if bl == q { 0 } else if bl.starts_with(&q) { 1 } else { 2 };
        rank_a
            .cmp(&rank_b)
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| al.cmp(&bl))
    });
    matches.truncate(SEARCH_RESULT_LIMIT);
    matches
}

fn search_in_path_recursive(dir: &Path, q: &str, matches: &mut Vec<DirectoryEntry>, depth: u32) {
    if depth > 5 || matches.len() >= SEARCH_RESULT_LIMIT * 2 {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }

        let path = entry.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let is_directory = ft.is_dir();
        if name.starts_with('.')
            || name == "Library"
            || name == "node_modules"
            || name == "target"
            || (is_directory && crate::platform::should_skip_child_dir(dir, &name))
        {
            continue;
        }

        if name.to_lowercase().contains(q) {
            let size = if is_directory {
                0
            } else {
                entry.metadata().map(|m| file_physical_size(&path, &m)).unwrap_or(0)
            };

            matches.push(DirectoryEntry {
                name: name.clone(),
                path: path.to_string_lossy().to_string(),
                is_directory,
                size,
            });

            if matches.len() >= SEARCH_RESULT_LIMIT * 2 {
                return;
            }
        }

        if is_directory && !name.ends_with(".app") {
            if let Ok(meta) = entry.metadata() {
                if crate::platform::should_skip_special_entry(&meta) {
                    continue;
                }
            }
            search_in_path_recursive(&path, q, matches, depth + 1);
        }
    }
}
