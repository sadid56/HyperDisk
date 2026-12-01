use crate::models::{CleanupResult, SystemDrive, UserFolder};
use crate::services::scanner::{compute_physical_size, RawDirEntries, SeenInodes};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    true
}

pub fn request_full_disk_access(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    if let Ok(env_term) = std::env::var("TERMINAL") {
        if !env_term.trim().is_empty() {
            if let Ok(status) = std::process::Command::new(&env_term)
                .current_dir(dir_path)
                .status()
            {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }

    if let Ok(status) = std::process::Command::new("xdg-terminal-exec")
        .current_dir(dir_path)
        .status()
    {
        if status.success() {
            return Ok(());
        }
    }

    if std::process::Command::new("sensible-terminal")
        .current_dir(dir_path)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }

    if std::process::Command::new("x-terminal-emulator")
        .current_dir(dir_path)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }

    let fallback_terminals = [
        "ptyxis",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "alacritty",
        "kitty",
        "foot",
        "terminator",
        "tilix",
        "xterm",
    ];

    for term in fallback_terminals.iter() {
        if std::process::Command::new(term)
            .current_dir(dir_path)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }

    Err("Failed to open terminal: Could not launch system terminal emulator".to_string())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    let path = Path::new(target_path);
    let dir = if path.is_dir() {
        target_path
    } else {
        path.parent()
            .map(|p| p.to_str().unwrap_or("."))
            .unwrap_or(".")
    };

    std::process::Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_disk_smart_status(_mount_point: &str) -> String {
    "Unknown".to_string()
}

pub fn should_skip_size_check(_path: &str) -> bool {
    false
}

pub fn is_dir_size_parallel_excluded(path_str: &str) -> bool {
    matches!(path_str, "/proc" | "/sys" | "/dev" | "/run")
}

pub fn is_tcc_protected_folder(_path: &str) -> bool {
    false
}

// ─── Linux Removable Drive Discovery Helpers ─────────────────────────────────

fn read_trimmed_file(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|value| value.trim().to_string())
}

fn read_u64_file(path: &Path) -> Option<u64> {
    read_trimmed_file(path)?.parse::<u64>().ok()
}

fn linux_device_total_space(device: &str) -> Option<u64> {
    let base = Path::new("/sys/class/block").join(device);
    let sectors = read_u64_file(&base.join("size"))?;
    let block_size = read_u64_file(&base.join("queue/logical_block_size")).unwrap_or(512);
    Some(sectors.saturating_mul(block_size))
}

fn linux_mount_info(device: &str) -> Option<(String, String)> {
    let mounts = fs::read_to_string("/proc/mounts").ok()?;
    let device_variants = [format!("/dev/{}", device), device.to_string()];

    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let source = parts.next()?;
        let mount_point = parts.next()?;
        let fs_type = parts.next().unwrap_or("unknown");

        if device_variants.iter().any(|candidate| source == candidate) {
            return Some((mount_point.to_string(), fs_type.to_string()));
        }
    }

    None
}

fn normalize_path_string(path: &str) -> String {
    let mut normalized = path.trim().replace('\\', "/").to_lowercase();
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    normalized
}

fn device_basename(device: &str) -> String {
    let device = device.trim();
    if device.is_empty() {
        return String::new();
    }

    let mut base = device.to_string();
    if let Some(stripped) = base.strip_suffix(|c: char| c.is_ascii_digit()) {
        base = stripped.to_string();
    }

    if let Some(stripped) = base.strip_suffix('p') {
        if stripped.chars().any(|c| c.is_ascii_digit()) {
            base = stripped.to_string();
        }
    }

    base
}

fn linux_existing_device_names(drives: &[SystemDrive]) -> HashSet<String> {
    drives
        .iter()
        .flat_map(|drive| {
            let raw = drive.name.trim().to_string();
            let mount = drive.mount_point.trim().to_string();
            let mut names = Vec::new();

            if !raw.is_empty() {
                names.push(normalize_path_string(&device_basename(&raw)));
                names.push(normalize_path_string(&raw));
            }

            if !mount.is_empty() {
                names.push(normalize_path_string(&mount));
            }

            names
        })
        .filter(|value| !value.is_empty())
        .collect()
}

pub fn collect_extra_removable_drives(drives: &mut Vec<SystemDrive>) {
    let seen = linux_existing_device_names(drives);
    let Ok(entries) = fs::read_dir("/sys/class/block") else {
        return;
    };

    for entry in entries.flatten() {
        let device_name = entry.file_name().to_string_lossy().to_string();
        if device_name.is_empty() || seen.contains(&normalize_path_string(&device_name)) {
            continue;
        }

        let device_path = entry.path();
        if device_path.join("partition").exists() {
            continue;
        }

        let removable =
            read_trimmed_file(&device_path.join("removable")).map_or(false, |value| value == "1");
        if !removable {
            continue;
        }

        let (mount_point, file_system) = linux_mount_info(&device_name)
            .unwrap_or_else(|| (String::new(), String::from("unknown")));
        let total_space = linux_device_total_space(&device_name).unwrap_or(0);
        let available_space = if mount_point.is_empty() {
            0
        } else {
            crate::services::disk::get_disk_space(&mount_point)
                .map(|info| info.available)
                .unwrap_or(0)
        };

        drives.push(SystemDrive {
            is_system: false,
            name: format!("/dev/{}", device_name),
            mount_point,
            total_space,
            available_space,
            file_system,
            is_removable: true,
            is_read_only: false,
            smart_status: String::from("Unknown"),
        });
    }
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();
    standard_paths.push(("Applications".to_string(), PathBuf::from("/Applications")));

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

    crate::services::disk::assemble_user_folders(standard_paths)
}

pub fn toggle_autostart(app_name: &str, enabled: bool) -> Result<(), String> {
    if let Some(home) = dirs::home_dir() {
        let autostart_dir = home.join(".config/autostart");
        let desktop_path = autostart_dir.join(format!("{}.desktop", app_name.to_lowercase()));

        if enabled {
            if !autostart_dir.exists() {
                fs::create_dir_all(&autostart_dir).map_err(|e| e.to_string())?;
            }
            let exe_path = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();

            let desktop_content = format!(
                r#"[Desktop Entry]
Type=Application
Version=1.0
Name={}
Comment={} startup launcher
Exec={}
Icon={}
Terminal=false
StartupNotify=false"#,
                app_name,
                app_name,
                exe_path,
                app_name.to_lowercase()
            );
            fs::write(&desktop_path, desktop_content).map_err(|e| e.to_string())?;
        } else if desktop_path.exists() {
            fs::remove_file(desktop_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ─── Scanner & Filesystem Implementations ────────────────────────────────────

pub fn set_low_thread_priority() {
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

pub fn file_physical_size(_path: &Path, meta: &fs::Metadata) -> u64 {
    let alloc = meta.blocks().saturating_mul(512);
    compute_physical_size(alloc, meta.len(), false)
}

pub fn should_skip_child_dir(parent_dir: &Path, entry_name: &str) -> bool {
    if parent_dir == Path::new("/") {
        return matches!(entry_name, "Volumes" | "dev" | "proc" | "sys" | "run");
    }
    false
}

pub fn should_skip_special_entry(_meta: &fs::Metadata) -> bool {
    false
}

pub fn dir_device_id(path: &Path) -> Option<u64> {
    fs::symlink_metadata(path).ok().map(|m| m.dev())
}

pub fn is_same_device(path: &Path, root_dev: Option<u64>) -> bool {
    match root_dev {
        Some(rdev) => fs::symlink_metadata(path)
            .map(|m| m.dev() == rdev)
            .unwrap_or(true),
        None => true,
    }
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

pub fn try_read_dir_bulk(_dir_path: &Path, _seen: &SeenInodes) -> Option<RawDirEntries> {
    None
}

pub fn try_read_dir_size_only_bulk(
    _dir_path: &Path,
    _seen: &SeenInodes,
) -> Option<(u64, Vec<PathBuf>, usize)> {
    None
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

pub fn collect_system_search_roots(_targets: &mut Vec<PathBuf>) {}

pub fn is_root_mount(normalized: &str) -> bool {
    normalized == "/"
}

pub fn send_notification(summary: &str, body: &str) {
    let _ = notify_rust::Notification::new()
        .summary(summary)
        .body(body)
        .show();
}

pub fn configure_tray_icon(
    mut tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    tray_builder
}

fn is_writable_by_user(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    unsafe { libc::access(c_path.as_ptr(), libc::W_OK) == 0 }
}

fn parse_desktop_entry(path: &Path) -> Option<(String, bool)> {
    let content = fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut in_main_section = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_main_section = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_main_section {
            continue;
        }
        if trimmed == "NoDisplay=true" || trimmed == "Hidden=true" {
            return None;
        }
        if name.is_none() {
            if let Some(val) = trimmed.strip_prefix("Name=") {
                if !val.trim().is_empty() {
                    name = Some(val.trim().to_string());
                }
            }
        }
    }
    let display_name = name?;
    let is_user_writable = is_writable_by_user(path)
        && path.parent().is_some_and(is_writable_by_user)
        && !crate::services::trash::is_protected_system_path(&path.to_string_lossy());
    Some((display_name, is_user_writable))
}

pub fn collect_installed_apps(_app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    use rayon::prelude::*;
    use std::collections::HashSet;

    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let app_dirs = [
        home.join(".local/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
    ];
    let config_dir = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
    let cache_dir = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| home.join(".local/share"));

    let mut seen_names: HashSet<String> = HashSet::new();
    let mut entries: Vec<(String, String, PathBuf, bool)> = Vec::new();
    for dir in app_dirs {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some((display_name, can_uninstall)) = parse_desktop_entry(&p) else {
                continue;
            };
            let key = display_name.to_lowercase();
            if key == "hyperdisk" || !can_uninstall || !seen_names.insert(key) {
                continue;
            }
            entries.push((display_name, stem.to_string(), p, can_uninstall));
        }
    }

    let mut apps: Vec<crate::models::InstalledApp> = entries
        .into_par_iter()
        .map(|(name, stem, path, can_uninstall)| {
            let mut leftovers = Vec::new();
            let mut leftover_size = 0u64;
            let name_lower = name.to_lowercase();
            for (kind, base) in [
                ("Config", &config_dir),
                ("Cache", &cache_dir),
                ("Data", &data_dir),
            ] {
                for cand_name in [&name, &stem, &name_lower] {
                    let candidate = base.join(cand_name);
                    if candidate.exists() && candidate.is_dir() {
                        let sz = crate::services::disk::get_dir_size_parallel(&candidate);
                        leftover_size += sz;
                        leftovers.push(crate::models::AppLeftover {
                            path: candidate.to_string_lossy().to_string(),
                            kind: kind.to_string(),
                            size: sz,
                        });
                        break;
                    }
                }
            }
            let flatpak_data = home.join(".var/app").join(&stem);
            if flatpak_data.exists() && flatpak_data.is_dir() {
                let sz = crate::services::disk::get_dir_size_parallel(&flatpak_data);
                leftover_size += sz;
                leftovers.push(crate::models::AppLeftover {
                    path: flatpak_data.to_string_lossy().to_string(),
                    kind: "Flatpak Data".to_string(),
                    size: sz,
                });
            }

            let app_size = fs::symlink_metadata(&path).map(|m| m.len()).unwrap_or(4096);
            let (safety, safety_reason) = if leftovers.iter().any(|l| l.size >= 50_000_000) {
                (
                    "caution",
                    "Includes user config/data directories with saved app state.".to_string(),
                )
            } else {
                (
                    "safe",
                    "User-owned desktop entry and user-level config/cache.".to_string(),
                )
            };
            crate::models::InstalledApp {
                name,
                path: path.to_string_lossy().to_string(),
                bundle_id: stem,
                app_size,
                leftovers,
                leftover_size,
                is_orphan: false,
                can_uninstall,
                is_system_app: false,
                safety: safety.to_string(),
                safety_reason,
            }
        })
        .collect();

    apps.sort_by_key(|a| std::cmp::Reverse(a.app_size + a.leftover_size));
    apps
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
        if crate::services::trash::is_protected_system_path(p_str) {
            block_reasons.push(format!("Protected OS path cannot be removed: {}", p_str));
        } else if p.exists() && (!is_writable_by_user(p) || !p.parent().is_some_and(is_writable_by_user)) {
            block_reasons.push(format!("Root/system permissions required to remove: {}", p_str));
        }
    }

    if bundle_id.starts_with("org.freedesktop.")
        || bundle_id.starts_with("org.gnome.")
        || bundle_id.starts_with("org.kde.")
    {
        block_reasons.push(format!(
            "{} may be a shared desktop runtime required by other apps.",
            app_name
        ));
    }

    let running_processes =
        crate::services::tools::find_running_processes_for_app(paths, app_name, bundle_id);
    if !running_processes.is_empty() {
        block_reasons.push(format!(
            "{} is currently running ({}). Close it before removing.",
            app_name,
            running_processes.join(", ")
        ));
    }

    if paths.iter().any(|p| p.contains("/.config/") || p.contains("/.local/share/")) {
        warnings.push("Includes user configuration or local application data.".to_string());
    }

    crate::models::RemoveSafetyReport {
        blocked: !block_reasons.is_empty(),
        block_reasons,
        warnings,
        running_processes,
    }
}
