mod bulk;

use crate::models::{CleanupResult, SystemDrive, UserFolder};
use crate::services::scanner::{compute_physical_size, RawDirEntries, SeenInodes};
use std::fs;
use std::os::macos::fs::MetadataExt as MacosMetadataExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    let path = Path::new("/Library/Application Support/com.apple.TCC/TCC.db");
    match fs::File::open(path) {
        Ok(_) => true,
        Err(err) => err.kind() != std::io::ErrorKind::PermissionDenied,
    }
}

pub fn request_full_disk_access(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-a", "Terminal", dir_path])
        .spawn()
        .map_err(|e| format!("Failed to open Terminal: {}", e))?;
    Ok(())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-R", target_path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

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

pub fn is_dir_size_parallel_excluded(path_str: &str) -> bool {
    matches!(path_str, "/System/Volumes" | "/Volumes" | "/dev" | "/.vol")
}

pub fn should_skip_size_check(path: &str) -> bool {
    let path_buf = PathBuf::from(path);
    if let Some(home_path) = dirs::home_dir() {
        let path_buf = path_buf.canonicalize().unwrap_or(path_buf);
        let home_path = home_path.canonicalize().unwrap_or(home_path);

        let library_dir = home_path.join("Library");
        let library_dir = library_dir.canonicalize().unwrap_or(library_dir);
        if path_buf.starts_with(&library_dir) || path_buf == library_dir {
            return true;
        }
    }
    !has_full_disk_access() && is_tcc_protected_folder(path)
}

pub fn is_tcc_protected_folder(path: &str) -> bool {
    let path_buf = PathBuf::from(path);
    if let Ok(home) = std::env::var("HOME") {
        let home_path = PathBuf::from(home);
        let protected_subdirs = [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Movies",
            "Music",
            "Library",
        ];
        protected_subdirs.iter().any(|subdir| {
            let p = home_path.join(subdir);
            path_buf.starts_with(&p) || path_buf == p
        })
    } else {
        false
    }
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();
    standard_paths.push(("Applications".to_string(), PathBuf::from("/Applications")));

    let has_fda = has_full_disk_access();
    if has_fda {
        if let Ok(p) = app.path().document_dir() {
            standard_paths.push(("Documents".to_string(), p));
        }
        if let Ok(p) = app.path().download_dir() {
            standard_paths.push(("Downloads".to_string(), p));
        }
        if let Ok(p) = app.path().desktop_dir() {
            standard_paths.push(("Desktop".to_string(), p));
        }
        if let Ok(p) = app.path().picture_dir() {
            standard_paths.push(("Pictures".to_string(), p));
        }
        if let Ok(p) = app.path().video_dir() {
            standard_paths.push(("Movies".to_string(), p));
        }
        if let Ok(p) = app.path().audio_dir() {
            standard_paths.push(("Music".to_string(), p));
        }
    } else if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        for (label, dir_name) in &[
            ("Documents", "Documents"),
            ("Downloads", "Downloads"),
            ("Desktop", "Desktop"),
            ("Pictures", "Pictures"),
            ("Movies", "Movies"),
            ("Music", "Music"),
        ] {
            let p = home.join(dir_name);
            if p.exists() && p.is_dir() {
                standard_paths.push((label.to_string(), p));
            }
        }
    }

    crate::services::disk::assemble_user_folders(standard_paths)
}

pub fn toggle_autostart(app_name: &str, enabled: bool) -> Result<(), String> {
    if let Some(home) = dirs::home_dir() {
        let plist_dir = home.join("Library/LaunchAgents");
        let plist_path = plist_dir.join(format!("com.{}.app.plist", app_name.to_lowercase()));

        if enabled {
            if !plist_dir.exists() {
                fs::create_dir_all(&plist_dir).map_err(|e| e.to_string())?;
            }
            let exe_path = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();

            let plist_content = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.{}.app</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--tray</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>"#,
                app_name.to_lowercase(),
                exe_path
            );
            fs::write(&plist_path, plist_content).map_err(|e| e.to_string())?;
        } else if plist_path.exists() {
            fs::remove_file(plist_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ─── Scanner & Filesystem Implementations ────────────────────────────────────

pub fn set_low_thread_priority() {
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
}

pub fn file_physical_size(_path: &Path, meta: &fs::Metadata) -> u64 {
    const SF_DATALESS: u32 = 0x4000_0000;
    let alloc = meta.blocks().saturating_mul(512);
    let is_dataless = (meta.st_flags() & SF_DATALESS) != 0;
    compute_physical_size(alloc, meta.len(), is_dataless)
}

pub fn should_skip_child_dir(parent_dir: &Path, entry_name: &str) -> bool {
    if parent_dir == Path::new("/") {
        return matches!(entry_name, "Volumes" | "dev" | "proc" | "sys" | ".vol");
    }
    if parent_dir == Path::new("/System") && entry_name == "Volumes" {
        return true;
    }

    let is_photos_bundle =
        entry_name.ends_with(".photoslibrary") || entry_name.ends_with(".photolibrary");
    if is_photos_bundle && !has_full_disk_access() {
        return true;
    }

    if matches!(
        entry_name,
        "Desktop" | "Documents" | "Downloads" | "Pictures" | "Movies" | "Music" | "Library" | ".Trash"
    ) {
        if let Some(home_path) = dirs::home_dir() {
            if parent_dir == home_path && !has_full_disk_access() {
                return true;
            }
        }
    }

    false
}

pub fn should_skip_special_entry(_meta: &fs::Metadata) -> bool {
    false
}

pub fn dir_device_id(_path: &Path) -> Option<u64> {
    None
}

pub fn is_same_device(_path: &Path, _root_dev: Option<u64>) -> bool {
    true
}

pub fn try_hardlink_id(_path: &Path, meta: &fs::Metadata) -> Option<(u64, u64)> {
    if meta.nlink() > 1 {
        Some((meta.dev(), meta.ino()))
    } else {
        None
    }
}

pub fn format_joined_path(parts: Vec<String>) -> String {
    let mut result = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            result.push_str(part);
        } else {
            if !result.ends_with('/') {
                result.push('/');
            }
            result.push_str(part);
        }
    }
    result
}

pub fn try_read_dir_bulk(dir_path: &Path, seen: &SeenInodes) -> Option<RawDirEntries> {
    bulk::read_dir_bulk(dir_path, seen).ok()
}

pub fn try_read_dir_size_only_bulk(
    dir_path: &Path,
    seen: &SeenInodes,
) -> Option<(u64, Vec<PathBuf>, usize)> {
    bulk::read_dir_size_only_bulk(dir_path, seen).ok()
}

// ─── Cleanup, Search, Disk, Notifications & Tray Implementations ─────────────

pub fn remove_symlink_path(path: &Path) -> Result<(), String> {
    fs::remove_file(path)
        .map_err(|e| format!("Failed to remove symlink {}: {}", path.display(), e))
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

#[cfg(debug_assertions)]
fn escape_applescript(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn send_notification(summary: &str, body: &str) {
    #[cfg(debug_assertions)]
    {
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            escape_applescript(body),
            escape_applescript(summary)
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output();
    }

    #[cfg(not(debug_assertions))]
    {
        let _ = notify_rust::set_application("com.hyperdisk");
        let _ = notify_rust::Notification::new()
            .summary(summary)
            .body(body)
            .show();
    }
}

pub fn configure_tray_icon(
    tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    _app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    let tray_icon = tauri::include_image!("icons/tray-icon.png");
    tray_builder.icon_templated(tray_icon)
}

/// Reads CFBundleIdentifier and icon file/name hint from a bundle's Info.plist in one pass.
fn read_bundle_metadata(app_path: &Path) -> (String, Option<String>) {
    let plist = app_path.join("Contents/Info.plist");
    if !plist.exists() {
        return (String::new(), None);
    }
    let Ok(output) = std::process::Command::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(&plist)
        .output()
    else {
        return (String::new(), None);
    };
    if !output.status.success() {
        return (String::new(), None);
    }
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return (String::new(), None);
    };
    let bundle_id = json
        .get("CFBundleIdentifier")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let icon_hint = json
        .get("CFBundleIconFile")
        .or_else(|| json.get("CFBundleIconName"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (bundle_id, icon_hint)
}

fn find_icns_path(app_path: &Path, icon_hint: Option<&str>) -> Option<PathBuf> {
    let res_dir = app_path.join("Contents/Resources");
    if !res_dir.is_dir() {
        return None;
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(hint) = icon_hint {
        candidates.push(res_dir.join(hint));
        if !hint.to_ascii_lowercase().ends_with(".icns") {
            candidates.push(res_dir.join(format!("{}.icns", hint)));
        }
    }
    candidates.push(res_dir.join("AppIcon.icns"));
    candidates.push(res_dir.join("app.icns"));
    candidates.push(res_dir.join("icon.icns"));

    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }

    fs::read_dir(&res_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("icns"))
        })
}

/// Converts a macOS .icns bundle icon into a cached 64x64 PNG data URL for instant UI rendering.
fn extract_app_icon_data_url(app_path: &Path, icon_hint: Option<&str>) -> Option<String> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::process::Stdio;
    use std::time::UNIX_EPOCH;

    let icns_path = find_icns_path(app_path, icon_hint)?;
    let meta = fs::metadata(&icns_path).ok()?;
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut hasher = DefaultHasher::new();
    app_path.hash(&mut hasher);
    icns_path.hash(&mut hasher);
    meta.len().hash(&mut hasher);
    mtime_secs.hash(&mut hasher);
    let cache_key = hasher.finish();

    let cache_dir = super::app_icon_cache_dir();
    let cached_png = cache_dir.join(format!("{:016x}.png", cache_key));

    if !cached_png.is_file() {
        let status = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-z", "64", "64"])
            .arg(&icns_path)
            .arg("--out")
            .arg(&cached_png)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()?;
        if !status.success() {
            let _ = fs::remove_file(&cached_png);
            return None;
        }
    }

    let png_bytes = fs::read(&cached_png).ok()?;
    if png_bytes.is_empty() {
        return None;
    }
    Some(format!("data:image/png;base64,{}", super::encode_base64(&png_bytes)))
}

fn collect_app_bundles(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 1 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if name.ends_with(".app") && p.is_dir() {
            out.push(p);
        } else if depth == 0 && p.is_dir() {
            collect_app_bundles(&p, depth + 1, out);
        }
    }
}

fn measure_path_physical(path: &Path) -> u64 {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Ok(meta) = fs::symlink_metadata(&target) {
        if meta.is_dir() {
            crate::services::disk::get_dir_size_parallel(&target)
        } else {
            crate::services::scanner::file_physical_size(&target, &meta)
        }
    } else {
        0
    }
}

fn is_writable_by_user(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    unsafe { libc::access(c_path.as_ptr(), libc::W_OK) == 0 }
}

fn can_user_uninstall_app(app_path: &Path) -> (bool, bool) {
    let path_str = app_path.to_string_lossy();
    let is_system = path_str.starts_with("/System/")
        || crate::services::trash::is_protected_system_path(&path_str);
    if is_system {
        return (false, true);
    }

    // Dynamic check: both the bundle and its parent directory must allow user write access
    let parent_writable = app_path.parent().is_some_and(is_writable_by_user);
    let self_writable = is_writable_by_user(app_path);
    (parent_writable && self_writable, false)
}

pub fn collect_installed_apps(_app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    use rayon::prelude::*;
    use std::collections::HashSet;

    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };

    let app_dirs = [
        PathBuf::from("/Applications"),
        home.join("Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Cryptexes/App/System/Applications"),
    ];
    let mut bundle_paths = Vec::new();
    for dir in app_dirs {
        if dir.exists() {
            collect_app_bundles(&dir, 0, &mut bundle_paths);
        }
    }

    // Track all installed apps & vendor segments for accurate orphan detection
    let mut known_tokens: HashSet<String> = HashSet::new();
    for p in &bundle_paths {
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            let lower = stem.to_lowercase();
            known_tokens.insert(lower.clone());
            known_tokens.insert(lower.replace(' ', ""));
            for word in lower.split(|c: char| !c.is_alphanumeric()) {
                if word.len() >= 4 {
                    known_tokens.insert(word.to_string());
                }
            }
        }
    }

    let library = home.join("Library");
    let lib_roots: [(&str, PathBuf); 9] = [
        ("App Support", library.join("Application Support")),
        ("Caches", library.join("Caches")),
        ("Containers", library.join("Containers")),
        ("Group Containers", library.join("Group Containers")),
        ("HTTP Storages", library.join("HTTPStorages")),
        ("WebKit", library.join("WebKit")),
        ("Preferences", library.join("Preferences")),
        ("Logs", library.join("Logs")),
        ("Saved State", library.join("Saved Application State")),
    ];

    let has_fda = has_full_disk_access();
    let lib_entries: Vec<(&str, String, String, PathBuf)> = if has_fda {
        lib_roots
            .iter()
            .flat_map(|(kind, root)| {
                let Ok(rd) = fs::read_dir(root) else {
                    return Vec::new();
                };
                rd.flatten()
                    .map(|entry| {
                        let fname = entry.file_name().to_string_lossy().to_string();
                        let lower = fname.to_lowercase();
                        (*kind, fname, lower, entry.path())
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    } else {
        // Without Full Disk Access, reading ~/Library/Containers or Group Containers
        // can trigger macOS "access data from other apps" TCC prompts.
        Vec::new()
    };

    // Keep user-installed apps (including root-owned .pkg apps in /Applications,
    // marked with `can_uninstall = false`), while excluding SIP-protected /System apps
    // and keeping them in `known_tokens` so their ~/Library data isn't flagged as orphan.
    let mut apps_with_ids: Vec<(String, PathBuf, String, bool, Option<String>)> = bundle_paths
        .into_par_iter()
        .filter_map(|app_path| {
            let name = app_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            if name.is_empty() || name.eq_ignore_ascii_case("HyperDisk") {
                return None;
            }
            let (can_uninstall, is_system_app) = can_user_uninstall_app(&app_path);
            if is_system_app {
                return None;
            }
            let (bundle_id, icon_hint) = read_bundle_metadata(&app_path);
            let icon_data_url = extract_app_icon_data_url(&app_path, icon_hint.as_deref());
            Some((name, app_path, bundle_id, can_uninstall, icon_data_url))
        })
        .collect();

    for (_, _, bid, _, _) in &apps_with_ids {
        if !bid.is_empty() {
            let bid_lower = bid.to_lowercase();
            known_tokens.insert(bid_lower.clone());
            for seg in bid_lower.split('.') {
                if seg.len() >= 4
                    && !matches!(seg, "apps" | "desktop" | "client" | "helper" | "macos")
                {
                    known_tokens.insert(seg.to_string());
                }
            }
        }
    }

    let mut matched_leftover_paths: HashSet<PathBuf> = HashSet::new();

    struct AppCandidate<'a> {
        name: String,
        app_path: PathBuf,
        bundle_id: String,
        can_uninstall: bool,
        icon_data_url: Option<String>,
        matched: Vec<(&'a str, PathBuf)>,
    }

    // First match leftovers sequentially (fast string matching), then size in parallel
    let mut app_candidates: Vec<AppCandidate<'_>> = Vec::new();
    for (name, app_path, bundle_id, can_uninstall, icon_data_url) in apps_with_ids.drain(..) {
        let name_lower = name.to_lowercase();
        let name_compact = name_lower.replace(' ', "");
        let bid_lower = bundle_id.to_lowercase();

        let mut matched: Vec<(&str, PathBuf)> = Vec::new();
        for (kind, _fname, lower, path) in &lib_entries {
            if lower.starts_with('.') {
                continue;
            }
            let match_by_id = !bid_lower.is_empty()
                && (lower == &bid_lower
                    || lower == &format!("{}.plist", bid_lower)
                    || lower == &format!("{}.savedstate", bid_lower)
                    || lower.starts_with(&format!("{}.", bid_lower))
                    || (*kind == "Group Containers" && lower.ends_with(&format!(".{}", bid_lower))));
            let match_by_name = *kind != "Group Containers"
                && name_compact.len() >= 3
                && (lower == &name_lower || lower == &name_compact);

            if match_by_id || match_by_name {
                matched_leftover_paths.insert(path.clone());
                matched.push((*kind, path.clone()));
            }
        }
        app_candidates.push(AppCandidate {
            name,
            app_path,
            bundle_id,
            can_uninstall,
            icon_data_url,
            matched,
        });
    }

    let mut results: Vec<crate::models::InstalledApp> = app_candidates
        .into_par_iter()
        .map(|cand| {
            let app_size = measure_path_physical(&cand.app_path);
            let mut leftovers = Vec::new();
            let mut leftover_size = 0u64;
            for (kind, p) in cand.matched {
                let sz = measure_path_physical(&p);
                leftover_size += sz;
                leftovers.push(crate::models::AppLeftover {
                    path: p.to_string_lossy().to_string(),
                    kind: kind.to_string(),
                    size: sz,
                });
            }
            leftovers.sort_by_key(|l| std::cmp::Reverse(l.size));
            let has_user_data = leftovers
                .iter()
                .any(|l| matches!(l.kind.as_str(), "App Support" | "Containers" | "Group Containers") && l.size >= 10_000_000);
            let (safety, safety_reason) = if leftovers.iter().any(|l| l.kind == "Group Containers") {
                (
                    "risk",
                    "Includes shared Group Containers; verify no companion app relies on it.".to_string(),
                )
            } else if has_user_data {
                (
                    "caution",
                    "Includes App Support/Container data (profiles, databases, or settings).".to_string(),
                )
            } else {
                (
                    "safe",
                    "User-installed app; only removable bundle and caches/logs targeted.".to_string(),
                )
            };

            crate::models::InstalledApp {
                name: cand.name,
                path: cand.app_path.to_string_lossy().to_string(),
                bundle_id: cand.bundle_id,
                app_size,
                leftovers,
                leftover_size,
                is_orphan: false,
                can_uninstall: cand.can_uninstall,
                is_system_app: false,
                safety: safety.to_string(),
                safety_reason,
                icon_data_url: cand.icon_data_url,
            }
        })
        .collect();

    // Detect orphan leftovers in Containers & App Support (>= 5 MB, non-Apple, unmatched to any installed app or vendor)
    let orphan_candidates: Vec<(&str, String, PathBuf)> = lib_entries
        .into_iter()
        .filter(|(kind, fname, lower, path)| {
            (*kind == "Containers" || *kind == "App Support")
                && !matched_leftover_paths.contains(path)
                && path.is_dir()
                && !lower.starts_with("com.apple.")
                && !matches!(
                    lower.as_str(),
                    "apple" | "clouddocs" | "mobilesync" | "crashreporter" | "hyperdisk" | "icdd" | "addressbook" | "dock"
                )
                && !known_tokens.iter().any(|tok| {
                    tok.len() >= 4 && (lower == tok || lower.contains(tok))
                })
                && !fname.starts_with('.')
                && is_writable_by_user(path)
        })
        .map(|(kind, fname, _, path)| (kind, fname, path))
        .collect();

    let mut orphans: Vec<crate::models::InstalledApp> = orphan_candidates
        .into_par_iter()
        .filter_map(|(kind, fname, path)| {
            let sz = measure_path_physical(&path);
            if sz < 5_000_000 {
                return None;
            }
            let p_str = path.to_string_lossy().to_string();
            let (safety, safety_reason) = if sz >= 100_000_000 {
                (
                    "caution",
                    "Large leftover folder — may store VMs, backups, or data from a portable/external app.".to_string(),
                )
            } else {
                (
                    "safe",
                    "Orphan app data with no matching installed app; moves safely to Trash.".to_string(),
                )
            };
            Some(crate::models::InstalledApp {
                name: fname.clone(),
                path: p_str.clone(),
                bundle_id: if fname.contains('.') { fname } else { String::new() },
                app_size: 0,
                leftovers: vec![crate::models::AppLeftover {
                    path: p_str,
                    kind: kind.to_string(),
                    size: sz,
                }],
                leftover_size: sz,
                is_orphan: true,
                can_uninstall: true,
                is_system_app: false,
                safety: safety.to_string(),
                safety_reason,
                icon_data_url: None,
            })
        })
        .collect();

    results.append(&mut orphans);
    results.sort_by_key(|a| std::cmp::Reverse(a.app_size + a.leftover_size));
    results
}

pub fn check_app_remove_safety(
    paths: &[String],
    app_name: &str,
    bundle_id: &str,
) -> crate::models::RemoveSafetyReport {
    let mut block_reasons = Vec::new();
    let mut warnings = Vec::new();

    for p_str in paths {
        let p = Path::new(p_str);
        if p_str.starts_with("/System/") || crate::services::trash::is_protected_system_path(p_str) {
            block_reasons.push(format!("Protected OS path cannot be removed: {}", p_str));
        } else if p.exists() && (!is_writable_by_user(p) || !p.parent().is_some_and(is_writable_by_user)) {
            block_reasons.push(format!("Insufficient permissions to remove: {}", p_str));
        }
        if p_str.contains("/Library/Group Containers/") {
            warnings.push(format!("Shared Group Container targeted ({}) — other companion apps may use it.", p_str));
        }
    }

    let running_processes =
        crate::services::tools::find_running_processes_for_app(paths, app_name, bundle_id);
    if !running_processes.is_empty() {
        block_reasons.push(format!(
            "{} is currently running ({}). Quit the app before removing.",
            app_name,
            running_processes.join(", ")
        ));
    }

    if !bundle_id.is_empty() {
        if let Some(home) = dirs::home_dir() {
            let launch_agents = home.join("Library/LaunchAgents");
            if let Ok(rd) = fs::read_dir(launch_agents) {
                let bid_lower = bundle_id.to_lowercase();
                for entry in rd.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_lowercase();
                    if fname.contains(&bid_lower) {
                        warnings.push(format!("Background LaunchAgent found: {}", entry.file_name().to_string_lossy()));
                    }
                }
            }
        }
    }

    crate::models::RemoveSafetyReport {
        blocked: !block_reasons.is_empty(),
        block_reasons,
        warnings,
        running_processes,
    }
}
