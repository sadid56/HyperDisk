use crate::models::DevBloatItem;
use crate::services::disk::get_dir_size_parallel;
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn find_dev_bloat_recursive(
    dir: &Path,
    depth: u32,
    candidates: &mut Vec<(String, String, PathBuf, String)>,
) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let project_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Project")
            .to_string();

        if let Some(kind) = match name.as_str() {
            "node_modules" if dir.join("package.json").exists() => Some("Build & Deps"),
            "target" if dir.join("Cargo.toml").exists() => Some("Build & Deps"),
            ".venv" | "venv" if path.join("pyvenv.cfg").exists() => Some("Build & Deps"),
            ".next" if dir.join("package.json").exists() => Some("Build & Deps"),
            ".gradle" if dir.join("build.gradle").exists() || dir.join("build.gradle.kts").exists() => {
                Some("Build & Deps")
            }
            "CacheClip" | "Render Files" | "Media Cache Files" | "Media Cache" | "Peak Files" | "Proxy Media" => {
                Some("Media Cache")
            }
            "GPUCache" | "Code Cache" | "ShaderCache" | "DawnCache" | "GrShaderCache" | "shadercache" => {
                Some("App Cache")
            }
            "CrashDumps" | "Crash Reports" => Some("Temp & Logs"),
            _ => None,
        } {
            candidates.push((name, project_name, path, kind.to_string()));
            continue;
        }

        if crate::platform::should_skip_child_dir(dir, &name)
            || name == "Library"
            || name == "Applications"
            || name == ".Trash"
            || name == ".git"
            || name.ends_with(".app")
            || (name.starts_with('.') && depth == 0)
        {
            continue;
        }

        find_dev_bloat_recursive(&path, depth + 1, candidates);
    }
}

fn collect_app_heavy_caches(
    base: &Path,
    depth: u32,
    candidates: &mut Vec<(String, String, PathBuf, String)>,
) {
    if depth > 2 || !base.exists() || !base.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("Apple") {
            continue;
        }
        let app_label = base
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("App")
            .to_string();

        if matches!(
            name.as_str(),
            "GPUCache" | "Code Cache" | "ShaderCache" | "CacheStorage" | "CachedData" | "Cache" | "DXCache" | "GLCache"
        ) {
            candidates.push((name, app_label, path, "App Cache".to_string()));
            continue;
        }
        if matches!(name.as_str(), "Media Cache" | "Media Cache Files" | "CacheClip" | "Peak Files" | "Render Files" | "Proxy Media") {
            candidates.push((name, app_label, path, "Media Cache".to_string()));
            continue;
        }
        if matches!(name.as_str(), "CrashDumps" | "Crashpad" | "logs" | "Logs") {
            candidates.push((name, app_label, path, "Temp & Logs".to_string()));
            continue;
        }
        collect_app_heavy_caches(&path, depth + 1, candidates);
    }
}

pub fn scan_dev_bloat(target_path: Option<&str>) -> Vec<DevBloatItem> {
    let mut candidates: Vec<(String, String, PathBuf, String)> = Vec::new();

    if let Some(custom) = target_path {
        let p = Path::new(custom);
        if p.exists() && p.is_dir() {
            find_dev_bloat_recursive(p, 0, &mut candidates);
        }
    } else if let Some(home) = dirs::home_dir() {
        find_dev_bloat_recursive(&home, 0, &mut candidates);

        if crate::platform::has_full_disk_access() {
            if let Some(data_dir) = dirs::data_dir() {
                collect_app_heavy_caches(&data_dir, 0, &mut candidates);
            }
            if let Some(local_dir) = dirs::data_local_dir() {
                collect_app_heavy_caches(&local_dir, 0, &mut candidates);
            }
            if let Some(config_dir) = dirs::config_dir() {
                collect_app_heavy_caches(&config_dir, 0, &mut candidates);
            }

            // Cross-platform everyday creative & gaming heavy caches (using OS-aware user dirs)
            let docs_dir = dirs::document_dir().unwrap_or_else(|| home.join("Documents"));
            let videos_dir = dirs::video_dir().unwrap_or_else(|| home.join("Movies"));
            let mut media_roots = vec![
                ("Adobe", docs_dir.join("Adobe"), "Media Cache"),
                ("CapCut", videos_dir.join("CapCut/User Data/Cache"), "Media Cache"),
                ("Final Cut", videos_dir.clone(), "Media Cache"),
                ("Steam", home.join(".local/share/Steam/steamapps/shadercache"), "App Cache"),
                ("Steam", home.join("Library/Application Support/Steam/steamapps/shadercache"), "App Cache"),
            ];
            if let Some(local_d) = dirs::data_local_dir() {
                media_roots.push(("Steam", local_d.join("Steam/steamapps/shadercache"), "App Cache"));
            }
            if let Some(roaming_d) = dirs::data_dir() {
                media_roots.push(("Steam", roaming_d.join("Steam/steamapps/shadercache"), "App Cache"));
            }
            for (label, root, kind) in media_roots {
                if root.exists() && root.is_dir() {
                    if kind == "App Cache" {
                        candidates.push((
                            "Shader Cache".to_string(),
                            label.to_string(),
                            root,
                            kind.to_string(),
                        ));
                    } else {
                        collect_app_heavy_caches(&root, 0, &mut candidates);
                    }
                }
            }

            let derived = home.join("Library/Developer/Xcode/DerivedData");
            if derived.exists() && derived.is_dir() {
                if let Ok(entries) = fs::read_dir(&derived) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_dir() {
                            let fname = entry.file_name().to_string_lossy().to_string();
                            if !fname.starts_with('.') && fname != "ModuleCache.noindex" {
                                candidates.push((
                                    fname,
                                    "Xcode DerivedData".to_string(),
                                    p,
                                    "Build & Deps".to_string(),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    let mut seen_paths = HashSet::new();
    candidates.retain(|(_, _, p, _)| seen_paths.insert(p.clone()));

    let now = SystemTime::now();
    let mut items: Vec<DevBloatItem> = candidates
        .into_par_iter()
        .filter_map(|(name, project_name, path, kind)| {
            let size = get_dir_size_parallel(&path);
            let min_bytes = if kind == "Build & Deps" { 1_000_000 } else { 15_000_000 };
            if size < min_bytes {
                return None;
            }
            let days_old = fs::symlink_metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|mod_time| now.duration_since(mod_time).ok())
                .map(|d| d.as_secs() / 86400)
                .unwrap_or(0);

            Some(DevBloatItem {
                name,
                project_name,
                path: path.to_string_lossy().to_string(),
                kind,
                size,
                days_old,
            })
        })
        .collect();

    items.sort_by_key(|item| std::cmp::Reverse(item.size));
    items.truncate(80);
    items
}
