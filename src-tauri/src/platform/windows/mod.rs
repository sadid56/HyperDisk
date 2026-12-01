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
                &format!("\"{}\"", exe_path),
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
    mut tray_builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
    app: &tauri::App,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    tray_builder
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

pub fn collect_installed_apps(_app: &tauri::AppHandle) -> Vec<crate::models::InstalledApp> {
    use rayon::prelude::*;
    use std::collections::HashSet;

    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    if let Some(local_data) = dirs::data_local_dir() {
        roots.push((local_data.join("Programs"), false));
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
    let mut app_dirs = Vec::new();
    for (root, is_system_root) in roots {
        let root_writable = is_dir_writable_by_user(&root);
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let p_str = p.to_string_lossy().to_string();
                if p.is_dir()
                    && !name.starts_with('.')
                    && !name.eq_ignore_ascii_case("HyperDisk")
                    && !name.eq_ignore_ascii_case("WindowsApps")
                    && !crate::services::trash::is_protected_system_path(&p_str)
                    && seen_paths.insert(p_str)
                {
                    let can_uninstall = root_writable && is_dir_writable_by_user(&p);
                    if can_uninstall && !is_system_root {
                        app_dirs.push((name, p, can_uninstall, false));
                    } else if can_uninstall {
                        app_dirs.push((name, p, true, false));
                    }
                }
            }
        }
    }

    let mut apps: Vec<crate::models::InstalledApp> = app_dirs
        .into_par_iter()
        .map(|(name, path, can_uninstall, is_system_app)| {
            let app_size = crate::services::disk::get_dir_size_parallel(&path);
            let mut leftovers = Vec::new();
            let mut leftover_size = 0u64;
            for (kind, base_opt) in [("AppData", &roaming), ("LocalData", &local_app_data)] {
                if let Some(base) = base_opt {
                    let cand = base.join(&name);
                    if cand.exists() && cand.is_dir() {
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
