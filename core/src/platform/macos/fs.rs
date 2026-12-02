use crate::services::scanner::{compute_physical_size, RawDirEntries, SeenInodes};
use std::fs;
use std::os::macos::fs::MetadataExt as MacosMetadataExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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
    if is_photos_bundle && !super::has_full_disk_access() {
        return true;
    }

    if matches!(
        entry_name,
        "Desktop" | "Documents" | "Downloads" | "Pictures" | "Movies" | "Music" | "Library" | ".Trash"
    ) {
        if let Some(home_path) = dirs::home_dir() {
            if parent_dir == home_path && !super::has_full_disk_access() {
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
    super::bulk::read_dir_bulk(dir_path, seen).ok()
}

pub fn try_read_dir_size_only_bulk(
    dir_path: &Path,
    seen: &SeenInodes,
) -> Option<(u64, Vec<PathBuf>, usize)> {
    super::bulk::read_dir_size_only_bulk(dir_path, seen).ok()
}


pub fn remove_symlink_path(path: &Path) -> Result<(), String> {
    fs::remove_file(path)
        .map_err(|e| format!("Failed to remove symlink {}: {}", path.display(), e))
}

