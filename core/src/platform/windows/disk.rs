use crate::models::{CleanupResult, SystemDrive};
use std::fs;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::path::PathBuf;
use sysinfo::Disks;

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
            volume.as_raw_handle(),
            IOCTL_STORAGE_PREDICT_FAILURE,
            std::ptr::null(),
            0,
            (&mut prediction as *mut STORAGE_PREDICT_FAILURE).cast(),
            std::mem::size_of_val(&prediction) as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 4 {
        "Unknown"
    } else if prediction.PredictFailure != 0 {
        "Failing"
    } else {
        "Verified"
    }
    .into()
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

pub fn is_platform_pseudo_filesystem(_normalized: &str) -> bool {
    false
}

pub fn is_system_volume(mount: &str) -> bool {
    std::env::var("SystemDrive")
        .is_ok_and(|drive| drive.eq_ignore_ascii_case(mount.trim_end_matches(['/', '\\'])))
}
