use super::{
    delete_items_with_progress, delete_paths_with_progress, measure_path_size, safe_remove_path,
    DETAILS_LIMIT, MAX_FILE_SCAN_DEPTH,
};
use crate::models::{CleanupResult, CleanupSuggestion, DirectoryEntry};
use crate::services::disk::get_dir_size_parallel;
use crate::services::scanner::file_physical_size;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::Manager;

pub fn is_older_than_hours(path: &Path, hours: u64) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    elapsed >= Duration::from_secs(hours.saturating_mul(3600))
}

fn tree_descendants_older_than(dir: &Path, hours: u64, depth: u32) -> bool {
    if depth > MAX_FILE_SCAN_DEPTH {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            return false;
        };
        let Ok(ft) = entry.file_type() else {
            return false;
        };
        if ft.is_symlink() {
            continue;
        }
        let child = entry.path();
        if !is_older_than_hours(&child, hours) {
            return false;
        }
        if ft.is_dir() && !tree_descendants_older_than(&child, hours, depth + 1) {
            return false;
        }
    }
    true
}

/// Checks that `path` and all non-symlink descendants were modified at least `hours` ago.
pub fn is_tree_older_than_hours(path: &Path, hours: u64) -> bool {
    if !is_older_than_hours(path, hours) {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return true;
    }
    tree_descendants_older_than(path, hours, 0)
}

pub fn is_macos_protected_cache_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.starts_with("com.apple.") {
        return true;
    }
    matches!(
        lower.as_str(),
        "cloudkit"
            | "familycircle"
            | "geoservices"
            | "metadata"
            | "passkit"
            | "com.hyperdisk"
            | "google"
            | "bravesoftware"
            | "microsoft edge"
            | "firefox"
            | "homebrew"
            | "pip"
            | "yarn"
            | "pnpm"
            | "composer"
            | "go-build"
            | "cocoapods"
    )
}

pub fn is_linux_protected_cache_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "thumbnails"
            | "mozilla"
            | "google-chrome"
            | "chromium"
            | "bravesoftware"
            | "pip"
            | "yarn"
            | "pnpm"
            | "composer"
            | "go-build"
            | "huggingface"
            | "torch"
            | "ollama"
            | "mesa_shader_cache"
            | "mesa_shader_cache_db"
            | "fontconfig"
            | "dconf"
            | "pipewire"
            | "pulse"
            | "gstreamer-1.0"
            | "flatpak"
            | "paru"
            | "yay"
            | "nvidia"
            | "radv_builtin_shaders"
            | "logs"
            | "crash"
    )
}

pub fn is_installer_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return false;
    }
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        ext.to_lowercase().as_str(),
        "dmg" | "pkg" | "exe" | "msi" | "deb" | "rpm" | "appimage"
    )
}

pub fn is_windows_thumbcache_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    lower.starts_with("thumbcache_") && lower.ends_with(".db")
}

/// Removes a FreeDesktop trash payload and its paired `.trashinfo` only on payload success.
pub fn remove_linux_trash_item(file_path: &Path, info_dir: &Path) -> Result<u64, String> {
    let freed = safe_remove_path(file_path)?;
    if let Some(file_name) = file_path.file_name() {
        let mut info_name = OsString::from(file_name);
        info_name.push(".trashinfo");
        let info_path = info_dir.join(info_name);
        if let Err(err) = fs::remove_file(&info_path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[HyperDisk Cleanup] Warning: removed trash payload {} but could not remove {}: {}",
                    file_path.display(),
                    info_path.display(),
                    err
                );
            }
        }
    }
    Ok(freed)
}

fn collect_dir_children(dir_path: &Path, out: &mut Vec<PathBuf>) {
    if !dir_path.exists() || !dir_path.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir_path) {
        for entry in entries.filter_map(Result::ok) {
            out.push(entry.path());
        }
    }
}

fn collect_dir_children_filtered<F>(dir_path: &Path, out: &mut Vec<PathBuf>, predicate: F)
where
    F: Fn(&Path, &str) -> bool,
{
    if !dir_path.exists() || !dir_path.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir_path) {
        for entry in entries.filter_map(Result::ok) {
            let p = entry.path();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if predicate(&p, name) {
                out.push(p);
            }
        }
    }
}

fn recycle_bin_root(drive: &str) -> PathBuf {
    let trimmed = drive.trim().trim_end_matches(['\\', '/']);
    if trimmed.ends_with(':') {
        PathBuf::from(format!("{}\\", trimmed)).join("$Recycle.Bin")
    } else {
        PathBuf::from(trimmed).join("$Recycle.Bin")
    }
}

#[derive(Debug, Clone)]
pub struct CleanupEnv {
    pub os: String,
    pub home: PathBuf,
    pub cache_dir: PathBuf,
    pub data_local_dir: PathBuf,
    pub downloads_dir: Option<PathBuf>,
    pub temp_dir: Option<PathBuf>,
    pub system_drive: String,
    pub windows_drives: Vec<String>,
    pub cargo_home: PathBuf,
    pub gradle_home: PathBuf,
    pub maven_repo: PathBuf,
    pub nuget_cache: Option<PathBuf>,
    pub npm_cache: Option<PathBuf>,
    pub pip_cache: Option<PathBuf>,
    pub go_cache: Option<PathBuf>,
    pub yarn_cache: Option<PathBuf>,
    pub brew_cache: Option<PathBuf>,
}

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

impl CleanupEnv {
    pub fn has_valid_home(&self) -> bool {
        !self.home.as_os_str().is_empty() && self.home.is_absolute()
    }

    pub fn from_system(app: &tauri::AppHandle) -> Self {
        let os = std::env::consts::OS.to_string();
        let home = app
            .path()
            .home_dir()
            .ok()
            .or_else(dirs::home_dir)
            .filter(|p| !p.as_os_str().is_empty() && p.is_absolute())
            .unwrap_or_default();

        let cache_dir = dirs::cache_dir().unwrap_or_else(|| match os.as_str() {
            "macos" => home.join("Library/Caches"),
            "windows" => home.join("AppData").join("Local"),
            _ => home.join(".cache"),
        });

        let data_local_dir = dirs::data_local_dir().unwrap_or_else(|| match os.as_str() {
            "macos" => home.join("Library/Application Support"),
            "windows" => home.join("AppData").join("Local"),
            _ => home.join(".local/share"),
        });

        let downloads_dir = app.path().download_dir().ok().or_else(dirs::download_dir);
        let temp_dir = Some(std::env::temp_dir());

        let system_drive = std::env::var("SystemDrive")
            .ok()
            .map(|s| s.trim().trim_end_matches(['\\', '/']).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "C:".to_string());

        let windows_drives = crate::platform::collect_windows_drives(&system_drive);

        let cargo_home = non_empty_env_path("CARGO_HOME").unwrap_or_else(|| home.join(".cargo"));
        let gradle_home =
            non_empty_env_path("GRADLE_USER_HOME").unwrap_or_else(|| home.join(".gradle"));
        let maven_repo =
            non_empty_env_path("M2_REPO").unwrap_or_else(|| home.join(".m2").join("repository"));

        Self {
            os,
            home,
            cache_dir,
            data_local_dir,
            downloads_dir,
            temp_dir,
            system_drive,
            windows_drives,
            cargo_home,
            gradle_home,
            maven_repo,
            nuget_cache: non_empty_env_path("NUGET_PACKAGES"),
            npm_cache: non_empty_env_path("NPM_CONFIG_CACHE"),
            pip_cache: non_empty_env_path("PIP_CACHE_DIR"),
            go_cache: non_empty_env_path("GOCACHE"),
            yarn_cache: non_empty_env_path("YARN_CACHE_FOLDER"),
            brew_cache: non_empty_env_path("HOMEBREW_CACHE"),
        }
    }

    #[cfg(test)]
    pub fn for_test(os: &str, home: PathBuf) -> Self {
        let (cache_dir, data_local_dir) = match os {
            "macos" => (
                home.join("Library/Caches"),
                home.join("Library/Application Support"),
            ),
            "windows" => (
                home.join("AppData").join("Local"),
                home.join("AppData").join("Local"),
            ),
            _ => (home.join(".cache"), home.join(".local/share")),
        };
        let cargo_home = home.join(".cargo");
        let gradle_home = home.join(".gradle");
        let maven_repo = home.join(".m2").join("repository");
        Self {
            os: os.to_string(),
            home,
            cache_dir,
            data_local_dir,
            downloads_dir: None,
            temp_dir: None,
            system_drive: "C:".to_string(),
            windows_drives: vec!["C:".to_string()],
            cargo_home,
            gradle_home,
            maven_repo,
            nuget_cache: None,
            npm_cache: None,
            pip_cache: None,
            go_cache: None,
            yarn_cache: None,
            brew_cache: None,
        }
    }
}

fn should_skip_browser_scan_dir(path: &Path, name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.starts_with("com.apple.") {
        return true;
    }
    if matches!(
        lower.as_str(),
        "node_modules"
            | ".git"
            | "target"
            | "trash"
            | "thumbnails"
            | "huggingface"
            | "ollama"
            | "torch"
            | "flatpak"
            | "homebrew"
            | "pip"
            | "yarn"
            | "pnpm"
            | "composer"
            | "go-build"
            | "cocoapods"
            | "cargo"
            | "wer"
            | "crashdumps"
            | "explorer"
            | "inetcache"
    ) {
        return true;
    }
    if lower == "windows" {
        if let Some(parent_name) = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
        {
            if parent_name.eq_ignore_ascii_case("microsoft") {
                return true;
            }
        }
    }
    false
}

fn push_unique_path(path: PathBuf, out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    if seen.insert(path.clone()) {
        out.push(path);
    }
}

fn is_chromium_profile_dir_name(name: &str) -> bool {
    name == "Default"
        || name == "Guest Profile"
        || name == "System Profile"
        || name.starts_with("Profile ")
}

fn has_chromium_profile_markers(profile_dir: &Path, subdirs_found: usize) -> bool {
    if subdirs_found >= 2 {
        return true;
    }
    if profile_dir.join("Cache").join("Cache_Data").is_dir()
        || profile_dir.join("Code Cache").join("js").is_dir()
        || profile_dir.join("Preferences").is_file()
        || profile_dir.join("Network").is_dir()
        || profile_dir.join("IndexedDB").is_dir()
    {
        return true;
    }
    if let Some(parent) = profile_dir.parent() {
        if parent.join("Local State").is_file() || parent.join("First Run").is_file() {
            return true;
        }
    }
    false
}

fn is_gecko_profile_dir(dir: &Path) -> bool {
    if dir.join("prefs.js").exists()
        || dir.join("times.json").exists()
        || dir.join("startupCache").exists()
    {
        return true;
    }
    if let Some(parent_name) = dir
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
    {
        if parent_name.eq_ignore_ascii_case("profiles") {
            return true;
        }
    }
    false
}

fn scan_for_browser_caches(
    dir: &Path,
    depth: u32,
    out: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) {
    if depth > 4 {
        return;
    }
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return;
    }

    let dir_name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if depth > 0 && should_skip_browser_scan_dir(dir, dir_name) {
        return;
    }

    let chromium_cache_subdirs = ["Cache", "Code Cache", "GPUCache"];

    if is_chromium_profile_dir_name(dir_name) {
        let mut candidate_caches = Vec::new();
        for sub in chromium_cache_subdirs {
            let sub_path = dir.join(sub);
            if let Ok(sub_meta) = fs::symlink_metadata(&sub_path) {
                if !sub_meta.file_type().is_symlink() && sub_meta.is_dir() {
                    candidate_caches.push(sub_path);
                }
            }
        }
        if !candidate_caches.is_empty()
            && has_chromium_profile_markers(dir, candidate_caches.len())
        {
            for sub_path in candidate_caches {
                push_unique_path(sub_path, out, seen);
            }
            return;
        }
    }

    if dir_name == "Cache" && dir.join("Cache_Data").is_dir() {
        push_unique_path(dir.to_path_buf(), out, seen);
        return;
    }

    let cache2 = dir.join("cache2");
    if let Ok(c2_meta) = fs::symlink_metadata(&cache2) {
        if !c2_meta.file_type().is_symlink() && c2_meta.is_dir() && is_gecko_profile_dir(dir) {
            push_unique_path(cache2, out, seen);
            return;
        }
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            let child = entry.path();
            if let Ok(ft) = entry.file_type() {
                if !ft.is_symlink() && ft.is_dir() {
                    scan_for_browser_caches(&child, depth + 1, out, seen);
                }
            }
        }
    }
}

pub fn discover_browser_caches(env: &CleanupEnv, has_fda: bool) -> Vec<PathBuf> {
    if !env.has_valid_home() || (env.os == "macos" && !has_fda) {
        return Vec::new();
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen_roots: HashSet<PathBuf> = HashSet::new();
    for root in [
        Some(env.cache_dir.clone()),
        Some(env.data_local_dir.clone()),
        if env.os != "macos" && env.os != "windows" {
            Some(env.home.join(".config"))
        } else {
            None
        },
    ]
    .into_iter()
    .flatten()
    {
        if root.exists() && root.is_dir() && seen_roots.insert(root.clone()) {
            roots.push(root);
        }
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for root in roots {
        scan_for_browser_caches(&root, 0, &mut out, &mut seen);
    }
    out
}

pub fn collect_cleanup_targets_with_env(
    env: &CleanupEnv,
    id: &str,
    has_fda: bool,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !env.has_valid_home() {
        return out;
    }

    let allow_protected_macos = env.os != "macos" || has_fda;

    match id {
        "trash" => match env.os.as_str() {
            "macos" => {
                if has_fda {
                    collect_dir_children(&env.home.join(".Trash"), &mut out);
                }
            }
            "windows" => {
                for drive in &env.windows_drives {
                    let recycle = recycle_bin_root(drive);
                    if let Ok(sid_dirs) = fs::read_dir(&recycle) {
                        for sid in sid_dirs.filter_map(Result::ok) {
                            let is_real_dir = sid
                                .file_type()
                                .map(|ft| !ft.is_symlink() && ft.is_dir())
                                .unwrap_or(false);
                            if is_real_dir {
                                collect_dir_children(&sid.path(), &mut out);
                            }
                        }
                    }
                }
            }
            _ => {
                collect_dir_children(&env.data_local_dir.join("Trash/files"), &mut out);
            }
        },
        "browser_caches" => {
            out = discover_browser_caches(env, has_fda);
        }
        "caches" => {
            let discovered_browsers = discover_browser_caches(env, has_fda);
            let mut excluded_top_dirs: HashSet<OsString> = HashSet::new();
            for browser_path in &discovered_browsers {
                if let Ok(rel) = browser_path.strip_prefix(&env.cache_dir) {
                    if let Some(first) = rel.components().next() {
                        excluded_top_dirs.insert(first.as_os_str().to_os_string());
                    }
                }
            }

            match env.os.as_str() {
                "macos" => {
                    if has_fda {
                        collect_dir_children_filtered(&env.cache_dir, &mut out, |p, name| {
                            let top_excluded = p
                                .file_name()
                                .map(|n| excluded_top_dirs.contains(n))
                                .unwrap_or(false);
                            !top_excluded
                                && !is_macos_protected_cache_name(name)
                                && is_tree_older_than_hours(p, 24)
                        });
                    }
                }
                "windows" => {
                    if let Some(tmp) = &env.temp_dir {
                        collect_dir_children_filtered(tmp, &mut out, |p, _| {
                            is_tree_older_than_hours(p, 24)
                        });
                    }
                    collect_dir_children(
                        &env.data_local_dir
                            .join("Microsoft")
                            .join("Windows")
                            .join("INetCache"),
                        &mut out,
                    );
                }
                _ => {
                    collect_dir_children_filtered(&env.cache_dir, &mut out, |p, name| {
                        let top_excluded = p
                            .file_name()
                            .map(|n| excluded_top_dirs.contains(n))
                            .unwrap_or(false);
                        !top_excluded
                            && !is_linux_protected_cache_name(name)
                            && is_tree_older_than_hours(p, 24)
                    });

                    let flatpak_apps = env.home.join(".var/app");
                    if let Ok(apps) = fs::read_dir(&flatpak_apps) {
                        for app_entry in apps.filter_map(Result::ok) {
                            let is_real_dir = app_entry
                                .file_type()
                                .map(|ft| !ft.is_symlink() && ft.is_dir())
                                .unwrap_or(false);
                            if !is_real_dir {
                                continue;
                            }
                            let app_cache = app_entry.path().join("cache");
                            collect_dir_children_filtered(&app_cache, &mut out, |p, name| {
                                !is_linux_protected_cache_name(name)
                                    && is_tree_older_than_hours(p, 24)
                            });
                        }
                    }
                }
            }
        }
        "gpu_shader_caches" => match env.os.as_str() {
            "windows" => {
                for dir in [
                    env.data_local_dir.join("D3DSCache"),
                    env.data_local_dir.join("NVIDIA").join("DXCache"),
                    env.data_local_dir.join("NVIDIA").join("GLCache"),
                    env.data_local_dir.join("AMD").join("DxCache"),
                    env.data_local_dir.join("Steam").join("htmlcache").join("Cache"),
                ] {
                    collect_dir_children(&dir, &mut out);
                }
            }
            "macos" => {
                if has_fda {
                    collect_dir_children(&env.cache_dir.join("com.valvesoftware.steam"), &mut out);
                    collect_dir_children(
                        &env.home
                            .join("Library/Application Support/Steam/steamapps/shadercache"),
                        &mut out,
                    );
                }
            }
            _ => {
                for dir in [
                    env.cache_dir.join("mesa_shader_cache"),
                    env.cache_dir.join("mesa_shader_cache_db"),
                    env.cache_dir.join("nvidia").join("GLCache"),
                    env.cache_dir.join("radv_builtin_shaders"),
                    env.data_local_dir
                        .join("Steam")
                        .join("steamapps")
                        .join("shadercache"),
                ] {
                    collect_dir_children(&dir, &mut out);
                }
            }
        },
        "dev_caches" => {
            collect_dir_children(&env.cargo_home.join("registry/cache"), &mut out);
            collect_dir_children(&env.gradle_home.join("caches"), &mut out);
            collect_dir_children(&env.maven_repo, &mut out);

            if let Some(nuget) = &env.nuget_cache {
                collect_dir_children(nuget, &mut out);
            } else {
                collect_dir_children(&env.home.join(".nuget").join("packages"), &mut out);
            }

            if let Some(npm) = &env.npm_cache {
                collect_dir_children(npm, &mut out);
            } else {
                collect_dir_children(&env.home.join(".npm/_cacache"), &mut out);
                collect_dir_children(&env.home.join(".npm/_logs"), &mut out);
                if env.os == "windows" {
                    collect_dir_children(&env.data_local_dir.join("npm-cache"), &mut out);
                }
            }

            collect_dir_children(&env.home.join(".bun/install/cache"), &mut out);

            match env.os.as_str() {
                "windows" => {
                    collect_dir_children(&env.data_local_dir.join("pnpm-cache"), &mut out);
                    collect_dir_children(&env.data_local_dir.join("Composer"), &mut out);
                }
                "macos" => {
                    if has_fda {
                        collect_dir_children(&env.cache_dir.join("pnpm"), &mut out);
                        collect_dir_children(&env.cache_dir.join("composer"), &mut out);
                    }
                }
                _ => {
                    collect_dir_children(&env.cache_dir.join("pnpm"), &mut out);
                    collect_dir_children(&env.cache_dir.join("composer"), &mut out);
                }
            }

            if let Some(go) = &env.go_cache {
                collect_dir_children(go, &mut out);
            } else if env.os != "macos" || has_fda {
                collect_dir_children(&env.cache_dir.join("go-build"), &mut out);
            }

            if env.os == "macos" && has_fda {
                collect_dir_children(
                    &env.home.join("Library/Developer/Xcode/DerivedData"),
                    &mut out,
                );
                collect_dir_children(&env.cache_dir.join("CocoaPods"), &mut out);
            }
        }
        "package_caches" => {
            if let Some(pip) = &env.pip_cache {
                collect_dir_children(pip, &mut out);
            } else {
                match env.os.as_str() {
                    "macos" => {
                        collect_dir_children(&env.home.join(".cache/pip"), &mut out);
                        if has_fda {
                            collect_dir_children(&env.cache_dir.join("pip"), &mut out);
                        }
                    }
                    "windows" => {
                        collect_dir_children(
                            &env.data_local_dir.join("pip").join("cache"),
                            &mut out,
                        );
                    }
                    _ => {
                        collect_dir_children(&env.cache_dir.join("pip"), &mut out);
                    }
                }
            }

            if let Some(yarn) = &env.yarn_cache {
                collect_dir_children(yarn, &mut out);
            } else {
                match env.os.as_str() {
                    "macos" => {
                        if has_fda {
                            collect_dir_children(&env.cache_dir.join("Yarn"), &mut out);
                        }
                    }
                    "windows" => {
                        collect_dir_children(
                            &env.data_local_dir.join("Yarn").join("Cache"),
                            &mut out,
                        );
                    }
                    _ => {
                        collect_dir_children(&env.cache_dir.join("yarn"), &mut out);
                        collect_dir_children(&env.cache_dir.join("paru"), &mut out);
                        collect_dir_children(&env.cache_dir.join("yay"), &mut out);
                    }
                }
            }

            if env.os == "macos" {
                if let Some(brew) = &env.brew_cache {
                    collect_dir_children(brew, &mut out);
                } else if has_fda {
                    collect_dir_children(&env.cache_dir.join("Homebrew"), &mut out);
                }
            }
        }
        "thumbnail_caches" => match env.os.as_str() {
            "linux" => {
                collect_dir_children(&env.cache_dir.join("thumbnails"), &mut out);
            }
            "windows" => {
                collect_dir_children_filtered(
                    &env.data_local_dir
                        .join("Microsoft")
                        .join("Windows")
                        .join("Explorer"),
                    &mut out,
                    |p, _| is_windows_thumbcache_file(p),
                );
            }
            _ => {}
        },
        "system_logs" => match env.os.as_str() {
            "macos" => {
                if has_fda {
                    collect_dir_children_filtered(
                        &env.home.join("Library/Logs"),
                        &mut out,
                        |p, name| {
                            name != "DiagnosticReports" && is_tree_older_than_hours(p, 24)
                        },
                    );
                }
            }
            "windows" => {
                let wer = env
                    .data_local_dir
                    .join("Microsoft")
                    .join("Windows")
                    .join("WER");
                collect_dir_children(&wer.join("ReportArchive"), &mut out);
                collect_dir_children(&wer.join("ReportQueue"), &mut out);
            }
            _ => {
                collect_dir_children(&env.cache_dir.join("logs"), &mut out);
            }
        },
        "crash_reports" => match env.os.as_str() {
            "macos" => {
                if has_fda {
                    collect_dir_children(
                        &env.home.join("Library/Logs/DiagnosticReports"),
                        &mut out,
                    );
                }
            }
            "windows" => {
                collect_dir_children(&env.data_local_dir.join("CrashDumps"), &mut out);
            }
            _ => {
                collect_dir_children(&env.cache_dir.join("crash"), &mut out);
            }
        },
        "downloads" if allow_protected_macos => {
            if let Some(dl) = &env.downloads_dir {
                collect_dir_children_filtered(dl, &mut out, |p, _| is_installer_file(p));
            }
        }
        _ => {}
    }

    out
}

pub fn get_cleanup_suggestions(app: &tauri::AppHandle) -> Vec<CleanupSuggestion> {
    let has_fda = crate::services::disk::has_full_disk_access();
    let env = CleanupEnv::from_system(app);

    let categories: &[(&str, &str, &str, &str)] = &[
        (
            "trash",
            "Trash Bin",
            "Files and folders moved to the system Trash",
            "safe",
        ),
        (
            "browser_caches",
            "Browser Caches",
            "Auto-discovered web caches across installed browsers (logins & history stay intact)",
            "safe",
        ),
        (
            "caches",
            "App & Temp Caches",
            "Third-party application caches and temporary files older than 24 hours",
            "safe",
        ),
        (
            "gpu_shader_caches",
            "Graphics & Game Shader Caches",
            "DirectX, Mesa, NVIDIA, AMD, and Steam shader caches (rebuilt automatically when needed)",
            "safe",
        ),
        (
            "dev_caches",
            "Developer & Dependency Caches",
            "Cached Cargo, Gradle, Maven, NuGet, npm, pnpm, Bun, Composer, Go, and Xcode caches",
            "safe",
        ),
        (
            "package_caches",
            "Package Caches",
            "Cached package downloads for Homebrew, pip, Yarn, and AUR helpers",
            "safe",
        ),
        (
            "thumbnail_caches",
            "Thumbnail Caches",
            "System-generated thumbnail preview caches",
            "safe",
        ),
        (
            "system_logs",
            "Application & User Logs",
            "Diagnostic logs older than 24 hours",
            "safe",
        ),
        (
            "crash_reports",
            "User Crash Reports",
            "Diagnostic crash reports and core dumps",
            "safe",
        ),
        (
            "downloads",
            "Old Installers in Downloads",
            "Installer packages (.dmg, .pkg, .exe, .msi, .deb, .rpm, .AppImage) in Downloads",
            "review",
        ),
    ];

    categories
        .iter()
        .map(|&(id, title, desc, safety)| {
            let targets = collect_cleanup_targets_with_env(&env, id, has_fda);
            let size: u64 = targets.iter().map(|p| measure_path_size(p)).sum();
            CleanupSuggestion {
                id: id.to_string(),
                title: title.to_string(),
                desc: desc.to_string(),
                size,
                safety: safety.to_string(),
            }
        })
        .collect()
}

pub fn perform_system_cleanup(app: &tauri::AppHandle, id: String) -> Result<CleanupResult, String> {
    let valid_ids = [
        "trash",
        "browser_caches",
        "caches",
        "gpu_shader_caches",
        "dev_caches",
        "package_caches",
        "thumbnail_caches",
        "system_logs",
        "crash_reports",
        "downloads",
    ];
    if !valid_ids.contains(&id.as_str()) {
        return Err(format!("Unknown cleanup category: {}", id));
    }

    let has_fda = crate::services::disk::has_full_disk_access();
    let env = CleanupEnv::from_system(app);
    let items_to_delete = collect_cleanup_targets_with_env(&env, &id, has_fda);

    if let Some(res) = crate::platform::try_empty_native_trash(app, &id, &items_to_delete) {
        return res;
    }

    if id == "trash" && env.os != "macos" && env.os != "windows" {
        let info_dir = env.data_local_dir.join("Trash/info");
        return Ok(delete_items_with_progress(
            app,
            &id,
            items_to_delete,
            |p| remove_linux_trash_item(p, &info_dir),
        ));
    }

    Ok(delete_paths_with_progress(app, &id, items_to_delete))
}

pub fn get_cleanup_details(app: &tauri::AppHandle, id: &str) -> Vec<DirectoryEntry> {
    let has_fda = crate::services::disk::has_full_disk_access();
    let env = CleanupEnv::from_system(app);
    let targets = collect_cleanup_targets_with_env(&env, id, has_fda);

    let mut entries = Vec::new();
    for path in targets {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let is_directory = meta.is_dir();
        let size = if is_directory {
            get_dir_size_parallel(&path)
        } else {
            file_physical_size(&path, &meta)
        };
        entries.push(DirectoryEntry {
            name,
            path: path.to_string_lossy().to_string(),
            is_directory,
            size,
        });
    }

    entries.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    entries.truncate(DETAILS_LIMIT);
    entries
}
