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
Exec="{}" --tray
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
    let dev = fs::symlink_metadata(path).ok().map(|m| m.dev())?;
    refresh_btrfs_sibling_devs();
    Some(dev)
}

static BTRFS_SIBLING_DEVS: std::sync::OnceLock<
    std::sync::RwLock<std::collections::HashMap<u64, HashSet<u64>>>,
> = std::sync::OnceLock::new();

fn refresh_btrfs_sibling_devs() {
    let Ok(mounts) = fs::read_to_string("/proc/mounts") else {
        return;
    };

    let mut by_source: std::collections::HashMap<String, Vec<u64>> =
        std::collections::HashMap::new();

    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let Some(source) = parts.next() else { continue };
        let Some(mount_raw) = parts.next() else { continue };
        let Some(fs_type) = parts.next() else { continue };

        if fs_type != "btrfs" || !source.starts_with("/dev/") {
            continue;
        }

        let mount_point = mount_raw
            .replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\012", "\n")
            .replace("\\134", "\\");

        if let Ok(meta) = fs::symlink_metadata(&mount_point) {
            by_source
                .entry(source.to_string())
                .or_default()
                .push(meta.dev());
        }
    }

    let mut map: std::collections::HashMap<u64, HashSet<u64>> = std::collections::HashMap::new();
    for devs in by_source.into_values() {
        if devs.len() > 1 {
            let group: HashSet<u64> = devs.iter().copied().collect();
            for dev in devs {
                map.insert(dev, group.clone());
            }
        }
    }

    let lock = BTRFS_SIBLING_DEVS.get_or_init(|| std::sync::RwLock::new(std::collections::HashMap::new()));
    if let Ok(mut guard) = lock.write() {
        *guard = map;
    }
}

pub fn is_same_device(path: &Path, root_dev: Option<u64>) -> bool {
    match root_dev {
        Some(rdev) => {
            let Ok(meta) = fs::symlink_metadata(path) else {
                return true;
            };
            let dev = meta.dev();
            if dev == rdev {
                return true;
            }
            if let Some(lock) = BTRFS_SIBLING_DEVS.get() {
                if let Ok(guard) = lock.read() {
                    if let Some(siblings) = guard.get(&rdev) {
                        return siblings.contains(&dev);
                    }
                }
            }
            false
        }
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
    tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    _app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    let tray_icon = tauri::include_image!("icons/tray-icon.png");
    tray_builder.icon(tray_icon)
}

fn is_writable_by_user(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    unsafe { libc::access(c_path.as_ptr(), libc::W_OK) == 0 }
}

struct DesktopEntryInfo {
    display_name: String,
    exec_line: Option<String>,
    working_dir: Option<String>,
    icon_name: Option<String>,
    is_user_writable: bool,
}

fn parse_desktop_entry(path: &Path) -> Option<DesktopEntryInfo> {
    let content = fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut exec_line = None;
    let mut working_dir = None;
    let mut icon_name = None;
    let mut entry_type: Option<String> = None;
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
        if entry_type.is_none() {
            if let Some(val) = trimmed.strip_prefix("Type=") {
                entry_type = Some(val.trim().to_string());
            }
        }
        if name.is_none() {
            if let Some(val) = trimmed.strip_prefix("Name=") {
                if !val.trim().is_empty() {
                    name = Some(val.trim().to_string());
                }
            }
        }
        if exec_line.is_none() {
            if let Some(val) = trimmed.strip_prefix("Exec=") {
                if !val.trim().is_empty() {
                    exec_line = Some(val.trim().to_string());
                }
            }
        }
        if working_dir.is_none() {
            if let Some(val) = trimmed.strip_prefix("Path=") {
                if !val.trim().is_empty() {
                    working_dir = Some(val.trim().to_string());
                }
            }
        }
        if icon_name.is_none() {
            if let Some(val) = trimmed.strip_prefix("Icon=") {
                if !val.trim().is_empty() {
                    icon_name = Some(val.trim().to_string());
                }
            }
        }
    }
    if let Some(t) = entry_type {
        if t != "Application" {
            return None;
        }
    }
    let display_name = name?;
    let is_user_writable = is_writable_by_user(path)
        && path.parent().is_some_and(is_writable_by_user)
        && !crate::services::trash::is_protected_system_path(&path.to_string_lossy());
    Some(DesktopEntryInfo {
        display_name,
        exec_line,
        working_dir,
        icon_name,
        is_user_writable,
    })
}

fn collect_steam_library_dirs(home: &Path, data_dir: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![
        data_dir.join("Steam/steamapps"),
        home.join(".steam/root/steamapps"),
        home.join(".steam/steam/steamapps"),
        home.join(".steam/debian-installation/steamapps"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps"),
        home.join("snap/steam/common/.local/share/Steam/steamapps"),
    ];

    // Also check Steam's own registry.vdf if present for custom InstallPath
    let reg_vdf = home.join(".steam/registry.vdf");
    if let Ok(text) = fs::read_to_string(&reg_vdf) {
        for key in ["\"InstallPath\"", "\"SteamPath\""] {
            if let Some(val) = parse_acf_value(&text, key.trim_matches('"')) {
                candidates.push(PathBuf::from(val).join("steamapps"));
            }
        }
    }

    let mut libraries = Vec::new();
    let mut seen = HashSet::new();

    for cand in candidates {
        let canonical = fs::canonicalize(&cand).unwrap_or(cand);
        if canonical.is_dir() && seen.insert(canonical.clone()) {
            let vdf = canonical.join("libraryfolders.vdf");
            if let Ok(text) = fs::read_to_string(&vdf) {
                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                        let lib_path = rest.trim().trim_matches('"');
                        if !lib_path.is_empty() {
                            let steamapps = PathBuf::from(lib_path).join("steamapps");
                            let steamapps_canon = fs::canonicalize(&steamapps).unwrap_or(steamapps);
                            if steamapps_canon.is_dir() && seen.insert(steamapps_canon.clone()) {
                                libraries.push(steamapps_canon);
                            }
                        }
                    }
                }
            }
            libraries.push(canonical);
        }
    }
    libraries
}

fn extract_steam_appid(exec_line: &str) -> Option<String> {
    if let Some(idx) = exec_line.find("steam://rungameid/") {
        let rest = &exec_line[idx + "steam://rungameid/".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return Some(digits);
        }
    }
    if let Some(idx) = exec_line.find("-applaunch") {
        let rest = exec_line[idx + "-applaunch".len()..].trim_start();
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return Some(digits);
        }
    }
    None
}

fn parse_acf_value(content: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&needle) {
            let val = rest.trim().trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn extract_exec_binary(exec_line: &str) -> Option<String> {
    let trimmed = exec_line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else if let Some(rest) = trimmed.strip_prefix('\'') {
        rest.split('\'').next()?
    } else {
        trimmed.split_whitespace().next()?
    };
    let clean = first.trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn resolve_in_path(bin: &str) -> Option<PathBuf> {
    let p = Path::new(bin);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn resolve_linux_app_size(
    desktop_path: &Path,
    stem: &str,
    exec_line: Option<&str>,
    working_dir: Option<&str>,
    steam_libs: &[PathBuf],
    home: &Path,
    data_dir: &Path,
) -> u64 {
    if let Some(exec) = exec_line {
        if let Some(appid) = extract_steam_appid(exec) {
            let acf_name = format!("appmanifest_{}.acf", appid);
            for lib in steam_libs {
                let acf_path = lib.join(&acf_name);
                if let Ok(acf) = fs::read_to_string(&acf_path) {
                    if let Some(installdir) = parse_acf_value(&acf, "installdir") {
                        let game_dir = lib.join("common").join(installdir);
                        if game_dir.is_dir() {
                            return crate::services::disk::get_dir_size_parallel(&game_dir);
                        }
                    }
                    if let Some(sz_str) = parse_acf_value(&acf, "SizeOnDisk") {
                        if let Ok(sz) = sz_str.parse::<u64>() {
                            if sz > 0 {
                                return sz;
                            }
                        }
                    }
                }
            }
        }
    }

    let path_str = desktop_path.to_string_lossy();
    if path_str.contains("/flatpak/") {
        for base in [
            data_dir.join("flatpak/app"),
            home.join(".local/share/flatpak/app"),
            PathBuf::from("/var/lib/flatpak/app"),
        ] {
            let app_dir = base.join(stem).join("current/active");
            if app_dir.is_dir() {
                return crate::services::disk::get_dir_size_parallel(&app_dir);
            }
        }
    }

    if let Some(wd) = working_dir {
        let wd_path = Path::new(wd);
        if wd_path.is_dir() && wd_path != home && wd_path != Path::new("/") {
            return crate::services::disk::get_dir_size_parallel(wd_path);
        }
    }

    if let Some(exec) = exec_line {
        if let Some(bin) = extract_exec_binary(exec) {
            if let Some(bin_path) = resolve_in_path(&bin) {
                let canonical = fs::canonicalize(&bin_path).unwrap_or_else(|_| bin_path.clone());
                if canonical.to_string_lossy().to_lowercase().ends_with(".appimage") {
                    if let Ok(meta) = fs::symlink_metadata(&canonical) {
                        return file_physical_size(&canonical, &meta);
                    }
                }
                if let Ok(rel) = canonical.strip_prefix("/opt") {
                    if let Some(top) = rel.components().next() {
                        let opt_dir = Path::new("/opt").join(top);
                        if opt_dir.is_dir() {
                            return crate::services::disk::get_dir_size_parallel(&opt_dir);
                        }
                    }
                }
                if let Ok(rel) = canonical.strip_prefix("/usr/lib") {
                    if let Some(top) = rel.components().next() {
                        let lib_dir = Path::new("/usr/lib").join(top);
                        if lib_dir.is_dir() {
                            return crate::services::disk::get_dir_size_parallel(&lib_dir);
                        }
                    }
                }
                if let Ok(meta) = fs::symlink_metadata(&canonical) {
                    if meta.is_file() {
                        return file_physical_size(&canonical, &meta);
                    }
                }
            }
        }
    }

    fs::symlink_metadata(desktop_path).map(|m| m.len()).unwrap_or(4096)
}

fn icon_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "svg" | "svgz" => Some("image/svg+xml"),
        "webp" => Some("image/webp"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

fn read_icon_as_data_url(path: &Path) -> Option<String> {
    let mime = icon_mime_for_path(path)?;
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 512 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(format!("data:{};base64,{}", mime, super::encode_base64(&bytes)))
}

fn collect_xdg_icon_roots(home: &Path, data_dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut share_bases = vec![
        data_dir.to_path_buf(),
        home.join(".local/share"),
        home.join(".nix-profile/share"),
        data_dir.join("flatpak/exports/share"),
        home.join(".local/share/flatpak/exports/share"),
        PathBuf::from("/usr/local/share"),
        PathBuf::from("/usr/share"),
        PathBuf::from("/var/lib/flatpak/exports/share"),
        PathBuf::from("/run/current-system/sw/share"),
    ];
    if let Ok(xdg_data_dirs) = std::env::var("XDG_DATA_DIRS") {
        for raw in xdg_data_dirs.split(':').filter(|s| !s.trim().is_empty()) {
            let cand = PathBuf::from(raw.trim());
            if !share_bases.contains(&cand) {
                share_bases.push(cand);
            }
        }
    }

    let mut icon_roots = Vec::new();
    let legacy_home_icons = home.join(".icons");
    if legacy_home_icons.is_dir() {
        icon_roots.push(legacy_home_icons);
    }
    let mut pixmap_dirs = Vec::new();
    for base in share_bases {
        let icons = base.join("icons");
        if icons.is_dir() && !icon_roots.contains(&icons) {
            icon_roots.push(icons);
        }
        let pixmaps = base.join("pixmaps");
        if pixmaps.is_dir() && !pixmap_dirs.contains(&pixmap_dirs_item(&pixmaps)) {
            pixmap_dirs.push(pixmaps);
        }
    }

    let mut themes = Vec::new();
    for root in &icon_roots {
        let hicolor = root.join("hicolor");
        if hicolor.is_dir() && !themes.contains(&hicolor) {
            themes.push(hicolor);
        }
    }
    for root in &icon_roots {
        if let Ok(rd) = fs::read_dir(root) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() && !themes.contains(&p) {
                    themes.push(p);
                }
            }
        }
    }
    (themes, pixmap_dirs)
}

#[inline]
fn pixmap_dirs_item(p: &Path) -> PathBuf {
    p.to_path_buf()
}

fn find_icon_in_dir(dir: &Path, name: &str) -> Option<PathBuf> {
    for ext in ["png", "svg", "webp", "jpg", "ico"] {
        let cand = dir.join(format!("{}.{}", name, ext));
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn resolve_linux_icon_data_url(
    icon_val: Option<&str>,
    desktop_path: &Path,
    icon_themes: &[PathBuf],
    pixmap_dirs: &[PathBuf],
) -> Option<String> {
    let icon = icon_val?.trim();
    if icon.is_empty() {
        return None;
    }

    let direct = Path::new(icon);
    if direct.is_absolute() {
        return read_icon_as_data_url(direct);
    }

    let clean_name = direct
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|_| icon_mime_for_path(direct).is_some())
        .unwrap_or(icon);

    // Check bundle-local share/icons or pixmaps near the .desktop file (Snap/AppImage/portable)
    if let Some(apps_dir) = desktop_path.parent() {
        if let Some(share_dir) = apps_dir.parent() {
            let local_pixmaps = share_dir.join("pixmaps");
            if let Some(found) = find_icon_in_dir(&local_pixmaps, clean_name) {
                if let Some(url) = read_icon_as_data_url(&found) {
                    return Some(url);
                }
            }
        }
    }

    const SIZES: &[&str] = &["64x64", "128x128", "48x48", "256x256", "scalable", "32x32", "512x512"];
    for theme in icon_themes {
        for size in SIZES {
            for sub in [theme.join(size).join("apps"), theme.join(size), theme.join("apps").join(size)] {
                if let Some(found) = find_icon_in_dir(&sub, clean_name) {
                    if let Some(url) = read_icon_as_data_url(&found) {
                        return Some(url);
                    }
                }
            }
        }
    }

    for pixmap in pixmap_dirs {
        if let Some(found) = find_icon_in_dir(pixmap, clean_name) {
            if let Some(url) = read_icon_as_data_url(&found) {
                return Some(url);
            }
        }
    }

    None
}

pub fn collect_installed_apps(_app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    use rayon::prelude::*;
    use std::collections::HashSet;

    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let config_dir = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
    let cache_dir = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| home.join(".local/share"));

    let mut app_dirs = vec![
        data_dir.join("applications"),
        data_dir.join("flatpak/exports/share/applications"),
        home.join(".local/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        home.join(".nix-profile/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
        PathBuf::from("/run/current-system/sw/share/applications"),
    ];
    if let Ok(xdg_data_dirs) = std::env::var("XDG_DATA_DIRS") {
        for raw in xdg_data_dirs.split(':').filter(|s| !s.trim().is_empty()) {
            let cand = PathBuf::from(raw.trim()).join("applications");
            if !app_dirs.contains(&cand) {
                app_dirs.push(cand);
            }
        }
    }

    let steam_libs = collect_steam_library_dirs(&home, &data_dir);
    let (icon_themes, pixmap_dirs) = collect_xdg_icon_roots(&home, &data_dir);

    let mut seen_names: HashSet<String> = HashSet::new();
    let mut entries: Vec<(
        String,
        String,
        PathBuf,
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
    )> = Vec::new();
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
            let Some(info) = parse_desktop_entry(&p) else {
                continue;
            };
            let key = info.display_name.to_lowercase();
            if key == "hyperdisk" || !seen_names.insert(key) {
                continue;
            }
            entries.push((
                info.display_name,
                stem.to_string(),
                p,
                info.exec_line,
                info.working_dir,
                info.icon_name,
                info.is_user_writable,
            ));
        }
    }

    let mut apps: Vec<crate::models::InstalledApp> = entries
        .into_par_iter()
        .map(|(name, stem, path, exec_line, working_dir, icon_name, can_uninstall)| {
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

            let app_size = resolve_linux_app_size(
                &path,
                &stem,
                exec_line.as_deref(),
                working_dir.as_deref(),
                &steam_libs,
                &home,
                &data_dir,
            );
            let is_system_app = !can_uninstall;
            let (safety, safety_reason) = if leftovers.iter().any(|l| l.size >= 50_000_000) {
                (
                    "caution",
                    "Includes user config/data directories with saved app state.".to_string(),
                )
            } else if is_system_app {
                (
                    "safe",
                    "Package-managed system application; user-level config/cache can be cleaned safely.".to_string(),
                )
            } else {
                (
                    "safe",
                    "User-owned desktop entry and user-level config/cache.".to_string(),
                )
            };
            let icon_data_url =
                resolve_linux_icon_data_url(icon_name.as_deref(), &path, &icon_themes, &pixmap_dirs);
            crate::models::InstalledApp {
                name,
                path: path.to_string_lossy().to_string(),
                bundle_id: stem,
                app_size,
                leftovers,
                leftover_size,
                is_orphan: false,
                can_uninstall,
                is_system_app,
                safety: safety.to_string(),
                safety_reason,
                icon_data_url,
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
