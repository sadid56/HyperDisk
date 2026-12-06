use crate::services::scanner::{RawDirEntries, SeenInodes};
use std::fs;
use std::os::windows::{
    ffi::OsStrExt,
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use std::path::{Path, PathBuf};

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
    const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;
    const FILE_ATTRIBUTE_COMPRESSED: u32 = 0x0000_0800;
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

    let attrs = meta.file_attributes();
    let is_cloud_placeholder = (attrs
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS))
        != 0;
    if is_cloud_placeholder {
        return 0;
    }
    if (attrs & (FILE_ATTRIBUTE_SPARSE_FILE | FILE_ATTRIBUTE_COMPRESSED)) == 0 {
        return meta.len();
    }
    use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
    use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut high = 0;
    unsafe {
        SetLastError(0);
        let low = GetCompressedFileSizeW(wide.as_ptr(), &mut high);
        if low == u32::MAX && GetLastError() != 0 {
            return meta.len();
        }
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
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let file = fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks <= 1
    {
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

pub fn remove_symlink_path(path: &Path) -> Result<(), String> {
    if let Err(err) = fs::remove_file(path) {
        fs::remove_dir(path)
            .map_err(|_| format!("Failed to remove symlink {}: {}", path.display(), err))?;
    }
    Ok(())
}
