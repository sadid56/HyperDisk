use crate::models::{CleanupResult, SystemDrive, UserFolder};
use crate::services::scanner::{RawDirEntries, SeenInodes};
use std::fs;
use std::os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle};
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use tauri::Manager;

pub fn has_full_disk_access() -> bool {
    true
}

pub fn request_full_disk_access(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

pub fn open_in_terminal(dir_path: &str) -> Result<(), String> {
    let target = Path::new(dir_path);
    if !target.is_dir() {
        return Err(format!("Directory does not exist: {}", dir_path));
    }
    std::process::Command::new("cmd")
        .args(["/c", "start", "", "cmd", "/k"])
        .current_dir(target)
        .spawn()
        .map_err(|e| format!("Failed to open terminal: {}", e))?;
    Ok(())
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    std::process::Command::new("explorer")
        .args(["/select,", target_path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_disk_smart_status(mount_point: &str) -> String {
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{IOCTL_STORAGE_PREDICT_FAILURE, STORAGE_PREDICT_FAILURE};

    let drive = mount_point.trim_end_matches(['/', '\\']);
    if drive.len() != 2 || !drive.ends_with(':') {
        return "Unknown".into();
    }
    let Ok(volume) = fs::OpenOptions::new().access_mode(0).open(format!(r"\\.\{}", drive)) else {
        return "Unknown".into();
    };
    let mut prediction: STORAGE_PREDICT_FAILURE = unsafe { std::mem::zeroed() };
    let mut returned = 0;
    let ok = unsafe {
        DeviceIoControl(
            volume.as_raw_handle(), IOCTL_STORAGE_PREDICT_FAILURE, std::ptr::null(), 0,
            (&mut prediction as *mut STORAGE_PREDICT_FAILURE).cast(), std::mem::size_of_val(&prediction) as u32,
            &mut returned, std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 4 { "Unknown" }
    else if prediction.PredictFailure != 0 { "Failing" }
    else { "Verified" }.into()
}

pub fn should_skip_size_check(_path: &str) -> bool {
    false
}

pub fn is_dir_size_parallel_excluded(_path_str: &str) -> bool {
    false
}

pub fn is_tcc_protected_folder(_path: &str) -> bool {
    false
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    let mut standard_paths = Vec::new();
    let program_files = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    standard_paths.push(("Applications".to_string(), program_files));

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
    let exe_path = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned();

    if enabled {
        std::process::Command::new("reg")
            .args([
                "add",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "/v",
                app_name,
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\" --tray", exe_path),
                "/f",
            ])
            .output()
            .map_err(|e| e.to_string())?;
    } else {
        std::process::Command::new("reg")
            .args([
                "delete",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "/v",
                app_name,
                "/f",
            ])
            .output()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ─── Scanner & Filesystem Implementations ────────────────────────────────────

pub fn set_low_thread_priority() {
    extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(h_thread: *mut std::ffi::c_void, n_priority: i32) -> i32;
    }
    unsafe {
        // THREAD_PRIORITY_BELOW_NORMAL (-1)
        SetThreadPriority(GetCurrentThread(), -1);
    }
}

pub fn file_physical_size(path: &Path, meta: &fs::Metadata) -> u64 {
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

    let attrs = meta.file_attributes();
    let is_cloud_placeholder = (attrs
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS))
        != 0;
    if is_cloud_placeholder { return 0; }
    use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
    use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut high = 0;
    unsafe {
        SetLastError(0);
        let low = GetCompressedFileSizeW(wide.as_ptr(), &mut high);
        if low == u32::MAX && GetLastError() != 0 { return meta.len(); }
        (u64::from(high) << 32) | u64::from(low)
    }
}

pub fn should_skip_child_dir(_parent_dir: &Path, _entry_name: &str) -> bool {
    false
}

pub fn should_skip_special_entry(meta: &fs::Metadata) -> bool {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

pub fn dir_device_id(_path: &Path) -> Option<u64> {
    None
}

pub fn is_same_device(_path: &Path, _root_dev: Option<u64>) -> bool {
    true
}

pub fn try_hardlink_id(path: &Path, _meta: &fs::Metadata) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    let file = fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 || info.nNumberOfLinks <= 1 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some((u64::from(info.dwVolumeSerialNumber), index))
}

pub fn format_joined_path(parts: Vec<String>) -> String {
    let mut pb = PathBuf::new();
    for part in parts {
        pb.push(part);
    }
    pb.to_string_lossy().into_owned()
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
    if let Err(err) = fs::remove_file(path) {
        fs::remove_dir(path)
            .map_err(|_| format!("Failed to remove symlink {}: {}", path.display(), err))?;
    }
    Ok(())
}

pub fn collect_windows_drives(system_drive: &str) -> Vec<String> {
    let mut drives = Vec::new();
    let disks = Disks::new_with_refreshed_list();
    for disk in disks.iter() {
        let mount = disk.mount_point().to_string_lossy();
        let prefix = mount.trim().trim_end_matches(['\\', '/']).to_string();
        if prefix.len() >= 2 && prefix.as_bytes()[1] == b':' && !drives.contains(&prefix) {
            drives.push(prefix);
        }
    }
    if drives.is_empty() {
        drives.push(system_drive.to_string());
    }
    drives
}

fn empty_windows_recycle_bin() -> Result<(), String> {
    #[link(name = "shell32")]
    extern "system" {
        fn SHEmptyRecycleBinW(
            hwnd: *mut std::ffi::c_void,
            psz_root_path: *const u16,
            dw_flags: u32,
        ) -> i32;
    }
    // SHERB_NOCONFIRMATION (1) | SHERB_NOPROGRESSUI (2) | SHERB_NOSOUND (4)
    const FLAGS: u32 = 0x0000_0007;
    // S_OK (0) or E_UNEXPECTED (-2147418113) when Recycle Bin is already empty
    const E_UNEXPECTED: i32 = -2147418113_i32;
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), FLAGS) };
    if hr == 0 || hr == E_UNEXPECTED {
        Ok(())
    } else {
        Err(format!(
            "SHEmptyRecycleBinW failed with HRESULT 0x{:08x}",
            hr as u32
        ))
    }
}

pub fn try_empty_native_trash(
    app: &tauri::AppHandle,
    id: &str,
    targets: &[PathBuf],
) -> Option<Result<CleanupResult, String>> {
    if id != "trash" {
        return None;
    }

    let total = targets.len();
    let freed_bytes: u64 = targets
        .iter()
        .map(|p| crate::services::tools::measure_path_size(p))
        .sum();
    crate::services::tools::emit_cleanup_progress(app, id, 0, total.max(1), "Recycle Bin");
    if let Err(err) = empty_windows_recycle_bin() {
        return Some(Err(err));
    }
    crate::services::tools::emit_cleanup_progress(
        app,
        id,
        total.max(1),
        total.max(1),
        "Recycle Bin",
    );
    Some(Ok(CleanupResult {
        deleted_count: total,
        skipped_count: 0,
        freed_bytes,
    }))
}

pub fn collect_system_search_roots(_targets: &mut Vec<PathBuf>) {}

pub fn is_root_mount(normalized: &str) -> bool {
    normalized.len() == 2 && normalized.as_bytes()[0].is_ascii_alphabetic() && normalized.ends_with(':')
}

pub fn collect_extra_removable_drives(_drives: &mut Vec<SystemDrive>) {}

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

fn is_dir_writable_by_user(dir: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x04000000;

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".hyperdisk_perm_{}_{}", std::process::id(), nonce));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            true
        }
        Err(_) => false,
    }
}

struct RegistryAppEntry {
    name: String,
    install_dir: PathBuf,
    display_icon: Option<PathBuf>,
    publisher: Option<String>,
}

fn clean_display_icon_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let without_idx = match trimmed.rsplit_once(',') {
        Some((path_part, idx_part))
            if idx_part
                .trim()
                .trim_start_matches('-')
                .chars()
                .all(|c| c.is_ascii_digit()) =>
        {
            path_part.trim().trim_matches('"')
        }
        _ => trimmed,
    };
    if without_idx.is_empty() {
        return None;
    }
    let p = PathBuf::from(without_idx);
    p.is_file().then_some(p)
}

fn collect_registry_installed_apps() -> Vec<RegistryAppEntry> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let keys = [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ];

    let mut results = Vec::new();
    for root_key in keys {
        let Ok(output) = std::process::Command::new("reg")
            .args(["query", root_key, "/s"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut display_name: Option<String> = None;
        let mut install_location: Option<String> = None;
        let mut display_icon: Option<String> = None;
        let mut publisher: Option<String> = None;
        let mut is_system_component = false;

        let flush = |name_opt: &mut Option<String>,
                     loc_opt: &mut Option<String>,
                     icon_opt: &mut Option<String>,
                     pub_opt: &mut Option<String>,
                     sys_comp: &mut bool,
                     out: &mut Vec<RegistryAppEntry>| {
            if !*sys_comp {
                if let (Some(name), Some(loc)) = (name_opt.take(), loc_opt.take()) {
                    let trimmed_loc = loc.trim().trim_matches('"');
                    if !trimmed_loc.is_empty() {
                        let pb = PathBuf::from(trimmed_loc);
                        if pb.is_dir() && !crate::services::trash::is_protected_system_path(trimmed_loc) {
                            let parsed_icon = icon_opt
                                .as_deref()
                                .and_then(clean_display_icon_path);
                            out.push(RegistryAppEntry {
                                name,
                                install_dir: pb,
                                display_icon: parsed_icon,
                                publisher: pub_opt.take(),
                            });
                        }
                    }
                }
            }
            *name_opt = None;
            *loc_opt = None;
            *icon_opt = None;
            *pub_opt = None;
            *sys_comp = false;
        };

        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with("HKEY_") {
                flush(
                    &mut display_name,
                    &mut install_location,
                    &mut display_icon,
                    &mut publisher,
                    &mut is_system_component,
                    &mut results,
                );
                continue;
            }
            let parts: Vec<&str> = trimmed.splitn(3, "    ").collect();
            if parts.len() < 3 {
                continue;
            }
            let val_name = parts[0].trim();
            let val_data = parts[2].trim();
            match val_name {
                "DisplayName" if !val_data.is_empty() => {
                    display_name = Some(val_data.to_string());
                }
                "InstallLocation" if !val_data.is_empty() => {
                    install_location = Some(val_data.to_string());
                }
                "DisplayIcon" if !val_data.is_empty() => {
                    display_icon = Some(val_data.to_string());
                }
                "Publisher" if !val_data.is_empty() => {
                    publisher = Some(val_data.to_string());
                }
                "SystemComponent" => {
                    is_system_component = val_data == "0x1" || val_data == "1";
                }
                _ => {}
            }
        }
        flush(
            &mut display_name,
            &mut install_location,
            &mut display_icon,
            &mut publisher,
            &mut is_system_component,
            &mut results,
        );
    }
    results
}

fn collect_windows_steam_games() -> Vec<(String, PathBuf, Option<u64>)> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut steam_roots = Vec::new();
    if let Ok(output) = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if let Some(idx) = line.find("REG_SZ") {
                let p = line[idx + 6..].trim().replace('/', "\\");
                if !p.is_empty() {
                    steam_roots.push(PathBuf::from(p).join("steamapps"));
                }
            }
        }
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        steam_roots.push(PathBuf::from(pf86).join("Steam").join("steamapps"));
    }

    let mut libraries = Vec::new();
    let mut seen_libs = std::collections::HashSet::new();
    for root in steam_roots {
        if root.is_dir() && seen_libs.insert(root.to_string_lossy().to_lowercase()) {
            let vdf = root.join("libraryfolders.vdf");
            if let Ok(text) = fs::read_to_string(&vdf) {
                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                        let lib_path = rest.trim().trim_matches('"').replace("\\\\", "\\");
                        if !lib_path.is_empty() {
                            let steamapps = PathBuf::from(lib_path).join("steamapps");
                            if steamapps.is_dir()
                                && seen_libs.insert(steamapps.to_string_lossy().to_lowercase())
                            {
                                libraries.push(steamapps);
                            }
                        }
                    }
                }
            }
            libraries.push(root);
        }
    }

    let mut games = Vec::new();
    for lib in libraries {
        let Ok(rd) = fs::read_dir(&lib) else {
            continue;
        };
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(acf) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let mut game_name = None;
            let mut installdir = None;
            let mut size_on_disk = None;
            for line in acf.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("\"name\"") {
                    game_name = Some(rest.trim().trim_matches('"').to_string());
                } else if let Some(rest) = t.strip_prefix("\"installdir\"") {
                    installdir = Some(rest.trim().trim_matches('"').to_string());
                } else if let Some(rest) = t.strip_prefix("\"SizeOnDisk\"") {
                    size_on_disk = rest.trim().trim_matches('"').parse::<u64>().ok();
                }
            }
            if let (Some(name), Some(dir_name)) = (game_name, installdir) {
                let game_dir = lib.join("common").join(dir_name);
                if game_dir.is_dir() {
                    games.push((name, game_dir, size_on_disk));
                }
            }
        }
    }
    games
}

fn is_helper_exe(stem_lower: &str) -> bool {
    stem_lower.starts_with("unins")
        || stem_lower.contains("uninstall")
        || stem_lower.starts_with("update")
        || stem_lower.ends_with("updater")
        || stem_lower.contains("crash")
        || stem_lower.starts_with("elevate")
        || stem_lower == "setup"
}

fn find_windows_icon_source(
    install_dir: &Path,
    app_name: &str,
    reg_icon: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(icon) = reg_icon {
        if icon.is_file() {
            return Some(icon.to_path_buf());
        }
    }

    let name_lower = app_name.to_lowercase();
    let name_compact = name_lower.replace(' ', "");
    let mut best_exe: Option<(i32, u64, PathBuf)> = None;
    let mut best_ico: Option<PathBuf> = None;

    let mut scan_dirs = vec![(install_dir.to_path_buf(), 0i32)];
    if let Ok(rd) = fs::read_dir(install_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                scan_dirs.push((p, 1));
            }
        }
    }

    for (dir, depth) in scan_dirs {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();

            if ext == "ico" {
                if stem == name_lower || stem == name_compact {
                    return Some(p);
                }
                if best_ico.is_none() && depth == 0 {
                    best_ico = Some(p);
                }
            } else if ext == "exe" && !is_helper_exe(&stem) {
                let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let mut score = if depth == 0 { 10 } else { 0 };
                if stem == name_lower || stem == name_compact {
                    score += 100;
                } else if stem.contains(&name_compact) || name_compact.contains(&stem) {
                    score += 40;
                }
                let replace = match &best_exe {
                    None => true,
                    Some((prev_score, prev_sz, _)) => (score, sz) > (*prev_score, *prev_sz),
                };
                if replace {
                    best_exe = Some((score, sz, p));
                }
            }
        }
    }

    best_ico.or_else(|| best_exe.map(|(_, _, p)| p))
}

fn extract_windows_icons_batch(sources: &[Option<PathBuf>]) -> Vec<Option<String>> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use std::time::UNIX_EPOCH;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let cache_dir = super::app_icon_cache_dir();
    let mut cache_paths: Vec<Option<PathBuf>> = vec![None; sources.len()];
    let mut pending: Vec<(PathBuf, PathBuf)> = Vec::new();

    for (idx, src_opt) in sources.iter().enumerate() {
        let Some(src) = src_opt else {
            continue;
        };
        let Ok(meta) = fs::metadata(src) else {
            continue;
        };
        let mtime_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut hasher = DefaultHasher::new();
        src.hash(&mut hasher);
        meta.len().hash(&mut hasher);
        mtime_secs.hash(&mut hasher);
        let cached_png = cache_dir.join(format!("{:016x}.png", hasher.finish()));
        if !cached_png.is_file() {
            pending.push((src.clone(), cached_png.clone()));
        }
        cache_paths[idx] = Some(cached_png);
    }

    if !pending.is_empty() {
        let manifest_path = cache_dir.join(format!("batch_{}.txt", std::process::id()));
        let mut manifest = String::new();
        for (src, dst) in &pending {
            manifest.push_str(&src.to_string_lossy());
            manifest.push('|');
            manifest.push_str(&dst.to_string_lossy());
            manifest.push('\n');
        }
        if fs::write(&manifest_path, manifest.as_bytes()).is_ok() {
            let ps_script = format!(
                "Add-Type -AssemblyName System.Drawing; \
                 Get-Content -LiteralPath '{}' -Encoding UTF8 | ForEach-Object {{ \
                   $parts = $_ -split '\\|', 2; \
                   if ($parts.Length -eq 2) {{ \
                     try {{ \
                       $src = $parts[0]; $dst = $parts[1]; \
                       $ico = [System.Drawing.Icon]::ExtractAssociatedIcon($src); \
                       if ($null -ne $ico) {{ \
                         $raw = $ico.ToBitmap(); \
                         $bmp = New-Object System.Drawing.Bitmap($raw, 64, 64); \
                         $bmp.Save($dst, [System.Drawing.Imaging.ImageFormat]::Png); \
                         $bmp.Dispose(); $raw.Dispose(); $ico.Dispose(); \
                       }} \
                     }} catch {{}} \
                   }} \
                 }}",
                manifest_path.to_string_lossy().replace('\'', "''")
            );
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps_script])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let _ = fs::remove_file(&manifest_path);
        }
    }

    cache_paths
        .into_iter()
        .map(|p_opt| {
            let p = p_opt?;
            let bytes = fs::read(p).ok()?;
            if bytes.is_empty() {
                return None;
            }
            Some(format!("data:image/png;base64,{}", super::encode_base64(&bytes)))
        })
        .collect()
}

fn clean_publisher_dir_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for suffix in [
        " Corporation",
        " Corp.",
        " Corp",
        " Incorporated",
        " Inc.",
        " Inc",
        " LLC",
        " Ltd.",
        " Ltd",
        " GmbH",
        " Co., Ltd.",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim_end_matches(',').trim().to_string();
            break;
        }
    }
    s
}

pub fn collect_installed_apps(_app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    use rayon::prelude::*;
    use std::collections::HashSet;

    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    if let Some(local_data) = dirs::data_local_dir() {
        roots.push((local_data.join("Programs"), false));
    }
    if let Some(home) = dirs::home_dir() {
        let scoop_apps = home.join("scoop").join("apps");
        if scoop_apps.is_dir() {
            roots.push((scoop_apps, false));
        }
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        roots.push((PathBuf::from(pf), true));
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        roots.push((PathBuf::from(pf86), true));
    }

    let roaming = dirs::config_dir();
    let local_app_data = dirs::data_local_dir();

    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut app_dirs: Vec<(String, PathBuf, bool, bool, Option<PathBuf>, Option<String>)> =
        Vec::new();

    for (name, path, _est_size) in collect_windows_steam_games() {
        let name_lower = name.to_lowercase();
        let p_norm = path.to_string_lossy().to_lowercase();
        if name.eq_ignore_ascii_case("HyperDisk")
            || crate::services::trash::is_protected_system_path(&path.to_string_lossy())
            || !seen_paths.insert(p_norm)
            || !seen_names.insert(name_lower)
        {
            continue;
        }
        let parent_writable = path.parent().is_some_and(is_dir_writable_by_user);
        let can_uninstall = parent_writable && is_dir_writable_by_user(&path);
        app_dirs.push((name, path, can_uninstall, false, None, None));
    }

    for entry in collect_registry_installed_apps() {
        let name_lower = entry.name.to_lowercase();
        let p_norm = entry.install_dir.to_string_lossy().to_lowercase();
        if entry.name.eq_ignore_ascii_case("HyperDisk")
            || crate::services::trash::is_protected_system_path(&entry.install_dir.to_string_lossy())
            || !seen_paths.insert(p_norm)
            || !seen_names.insert(name_lower)
        {
            continue;
        }
        let parent_writable = entry.install_dir.parent().is_some_and(is_dir_writable_by_user);
        let can_uninstall = parent_writable && is_dir_writable_by_user(&entry.install_dir);
        app_dirs.push((
            entry.name,
            entry.install_dir,
            can_uninstall,
            false,
            entry.display_icon,
            entry.publisher,
        ));
    }

    for (root, is_system_root) in roots {
        let root_writable = is_dir_writable_by_user(&root);
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let name_lower = name.to_lowercase();
                let p_str = p.to_string_lossy().to_string();
                let p_norm = p_str.to_lowercase();
                if p.is_dir()
                    && !name.starts_with('.')
                    && !name.eq_ignore_ascii_case("HyperDisk")
                    && !name.eq_ignore_ascii_case("WindowsApps")
                    && !name.eq_ignore_ascii_case("Common Files")
                    && !name.eq_ignore_ascii_case("ModifiableWindowsApps")
                    && !name.eq_ignore_ascii_case("Uninstall Information")
                    && !crate::services::trash::is_protected_system_path(&p_str)
                    && seen_paths.insert(p_norm)
                    && seen_names.insert(name_lower.clone())
                {
                    let is_builtin_windows = is_system_root
                        && (name_lower.starts_with("windows ")
                            || name_lower == "internet explorer");
                    let can_uninstall =
                        !is_builtin_windows && root_writable && is_dir_writable_by_user(&p);
                    app_dirs.push((name, p, can_uninstall, is_builtin_windows, None, None));
                }
            }
        }
    }

    let icon_sources: Vec<Option<PathBuf>> = app_dirs
        .par_iter()
        .map(|(name, path, _, _, reg_icon, _)| {
            find_windows_icon_source(path, name, reg_icon.as_deref())
        })
        .collect();
    let icon_urls = extract_windows_icons_batch(&icon_sources);

    let mut apps: Vec<crate::models::InstalledApp> = app_dirs
        .into_par_iter()
        .zip(icon_urls.into_par_iter())
        .map(|((name, path, can_uninstall, is_system_app, _, publisher), icon_data_url)| {
            let app_size = crate::services::disk::get_dir_size_parallel(&path);
            let mut leftovers = Vec::new();
            let mut leftover_size = 0u64;
            let mut matched_leftovers: HashSet<String> = HashSet::new();
            for (kind, base_opt) in [("AppData", &roaming), ("LocalData", &local_app_data)] {
                if let Some(base) = base_opt {
                    let mut candidates = vec![base.join(&name)];
                    if let Some(pub_raw) = publisher.as_deref() {
                        let pub_clean = clean_publisher_dir_name(pub_raw);
                        if !pub_clean.is_empty() {
                            candidates.push(base.join(&pub_clean).join(&name));
                        }
                        if pub_raw != pub_clean && !pub_raw.trim().is_empty() {
                            candidates.push(base.join(pub_raw.trim()).join(&name));
                        }
                    }
                    for cand in candidates {
                        let key = cand.to_string_lossy().to_lowercase();
                        if cand.exists() && cand.is_dir() && matched_leftovers.insert(key) {
                            let sz = crate::services::disk::get_dir_size_parallel(&cand);
                            leftover_size += sz;
                            leftovers.push(crate::models::AppLeftover {
                                path: cand.to_string_lossy().to_string(),
                                kind: kind.to_string(),
                                size: sz,
                            });
                        }
                    }
                }
            }
            let name_lower = name.to_lowercase();
            let (safety, safety_reason) = if name_lower.contains("redistributable")
                || name_lower.contains(".net")
                || name_lower.contains("webview2")
                || name_lower.contains("directx")
            {
                (
                    "risk",
                    "Shared system runtime — removing may break other installed apps.".to_string(),
                )
            } else if leftover_size >= 50_000_000 {
                (
                    "caution",
                    "Includes large AppData/LocalData user profiles or cached assets.".to_string(),
                )
            } else {
                (
                    "safe",
                    "User-writable application folder and associated AppData.".to_string(),
                )
            };
            crate::models::InstalledApp {
                name,
                path: path.to_string_lossy().to_string(),
                bundle_id: String::new(),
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

    let name_lower = app_name.to_lowercase();
    if name_lower.contains("redistributable")
        || name_lower.contains("visual c++")
        || name_lower.contains(".net")
        || name_lower.contains("webview2")
        || name_lower.contains("directx")
    {
        block_reasons.push(format!(
            "{} is a shared Windows runtime dependency; removing it may break other apps.",
            app_name
        ));
    }

    for p_str in paths {
        let p = Path::new(p_str);
        if crate::services::trash::is_protected_system_path(p_str) {
            block_reasons.push(format!("Protected OS path cannot be removed: {}", p_str));
        } else if p.is_dir() && !is_dir_writable_by_user(p) {
            block_reasons.push(format!("Administrator permission required to remove: {}", p_str));
        }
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

    if paths.iter().any(|p| p.contains("AppData")) {
        warnings.push("Includes AppData folders containing user settings or profiles.".to_string());
    }

    crate::models::RemoveSafetyReport {
        blocked: !block_reasons.is_empty(),
        block_reasons,
        warnings,
        running_processes,
    }
}
