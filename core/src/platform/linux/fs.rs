use crate::services::scanner::{compute_physical_size, RawDirEntries, SeenInodes};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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


pub fn remove_symlink_path(path: &Path) -> Result<(), String> {
    fs::remove_file(path)
        .map_err(|e| format!("Failed to remove symlink {}: {}", path.display(), e))
}

