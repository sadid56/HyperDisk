use crate::models::{
    DirectoryEntry, DiskSpaceInfo, SystemDrive, UserFolder
};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

const PSEUDO_FILESYSTEMS: &[&str] = &[
    "binderfs",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "fusectl",
    "mqueue",
    "overlay",
    "proc",
    "securityfs",
    "squashfs",
    "sysfs",
    "tmpfs",
    "tracefs",
];

const SENSITIVE_MOUNT_PREFIXES: &[&str] = &[
    "/boot",
    "/boot/efi",
    "/dev",
    "/etc",
    "/lib",
    "/lib64",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/sys",
    "/system",
    "/usr",
    "/var",
];

fn normalize_path_string(path: &str) -> String {
    let mut normalized = path.trim().replace('\\', "/").to_lowercase();
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    normalized
}

fn is_sensitive_mount_point(path: &str) -> bool {
    let normalized = normalize_path_string(path);

    SENSITIVE_MOUNT_PREFIXES.iter().any(|prefix| {
        let prefix_norm = normalize_path_string(prefix);
        normalized == prefix_norm || normalized.starts_with(&format!("{}/", prefix_norm))
    })
}

fn is_pseudo_filesystem(file_system: &str) -> bool {
    let normalized = file_system.trim().to_lowercase();
    if PSEUDO_FILESYSTEMS.iter().any(|fs| normalized == *fs) {
        return true;
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(contents) = fs::read_to_string("/proc/filesystems") {
            for line in contents.lines() {
                let mut parts = line.split_whitespace();
                if let (Some(tag), Some(fs_name)) = (parts.next(), parts.next()) {
                    if tag == "nodev"
                        && fs_name.eq_ignore_ascii_case(&normalized)
                        && !matches!(
                            normalized.as_str(),
                            "btrfs" | "zfs" | "fuse" | "fuseblk" | "nfs" | "nfs4" | "cifs" | "smb3" | "sshfs" | "9p"
                        )
                    {
                        return true;
                    }
                }
            }
        }
    }

    false
}

fn is_external_mount(path: &str) -> bool {
    let normalized = normalize_path_string(path);
    normalized.starts_with("/media/")
        || normalized.starts_with("/run/media/")
        || normalized.starts_with("/mnt/")
        || normalized.starts_with("/volumes/")
}

fn should_keep_mount(
    mount_str: &str,
    file_system: &str,
    total_space: u64,
    is_removable: bool,
    os: &str,
) -> bool {
    if is_pseudo_filesystem(file_system) {
        return false;
    }

    let external_like = is_removable || is_external_mount(mount_str);
    if !external_like && is_sensitive_mount_point(mount_str) {
        return false;
    }

    if os == "linux" {
        return external_like || is_root_mount_for_os(mount_str, os) || total_space > 0;
    }

    external_like || is_root_mount_for_os(mount_str, os)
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

fn sysfs_removable(device: &str) -> Option<bool> {
    let candidates = [device.to_string(), device_basename(device)]
        .into_iter()
        .filter(|s| !s.is_empty());

    for candidate in candidates {
        let path = Path::new("/sys/class/block").join(&candidate).join("removable");
        if let Ok(contents) = fs::read_to_string(&path) {
            return Some(contents.trim() == "1");
        }
    }

    None
}

fn is_root_mount_for_os(path: &str, os: &str) -> bool {
    let normalized = normalize_path_string(path);
    if os == std::env::consts::OS {
        return crate::platform::is_root_mount(&normalized);
    }
    if os == "windows" {
        normalized.len() == 2
            && normalized.as_bytes()[0].is_ascii_alphabetic()
            && normalized.ends_with(':')
    } else {
        normalized == "/"
    }
}

pub fn get_disk_space(target_path: &str) -> Option<DiskSpaceInfo> {
    let disks = Disks::new_with_refreshed_list();
    let target = Path::new(target_path);

    let mut best_match: Option<(&sysinfo::Disk, usize)> = None;

    
    for disk in disks.iter() {
        let mount = disk.mount_point();
        if target.starts_with(mount) {
            let match_len = mount.to_string_lossy().len();
            if best_match.is_none_or(|(_, len)| match_len > len) {
                best_match = Some((disk, match_len));
            }
        }
    }

    if let Some((disk, _)) = best_match {
        return Some(DiskSpaceInfo {
            total: disk.total_space(),
            available: disk.available_space(),
        });
    }

    if let Some(disk) = disks.iter().next() {
        return Some(DiskSpaceInfo {
            total: disk.total_space(),
            available: disk.available_space(),
        });
    }

    None
}

fn is_system_volume(mount: &str) -> bool {
    #[cfg(windows)]
    { std::env::var("SystemDrive").is_ok_and(|drive| drive.eq_ignore_ascii_case(mount.trim_end_matches(['/', '\\']))) }
    #[cfg(not(windows))]
    { mount == "/" }
}

pub fn get_system_drives() -> Vec<SystemDrive> {
    let disks = Disks::new_with_refreshed_list();
    let mut drives = Vec::new();

    for disk in disks.iter() {
        let raw_name = disk.name().to_string_lossy().to_string();
        let mount_str = disk.mount_point().to_string_lossy().to_string();
        let file_system = disk.file_system().to_string_lossy().to_string();
        let is_removable = sysfs_removable(&raw_name).unwrap_or_else(|| disk.is_removable());

        let name = if raw_name.trim().is_empty() {
            if mount_str == "/" {
                "Root Drive (/)"
            } else {
                &mount_str
            }
            .to_string()
        } else {
            raw_name
        };

        if !should_keep_mount(
            &mount_str,
            &file_system,
            disk.total_space(),
            is_removable,
            std::env::consts::OS,
        ) {
            continue;
        }

        let external_like = is_removable || is_external_mount(&mount_str);

        drives.push(SystemDrive {
            name,
            is_system: is_system_volume(&mount_str),
            mount_point: mount_str.clone(),
            total_space: disk.total_space(),
            available_space: disk.available_space(),
            file_system,
            is_removable: external_like,
            is_read_only: disk.is_read_only(),
            smart_status: get_disk_smart_status(&mount_str),
        });
    }

    crate::platform::collect_extra_removable_drives(&mut drives);

    // Deduplicate mounts backed by the exact same block device & filesystem
    // (e.g. Btrfs subvolumes like `/` and `/home` on `/dev/nvme0n1p2`, or bind mounts).
    // Sort so the primary mount (`/` or shortest mount path) comes first before deduping.
    drives.sort_by(|a, b| {
        a.is_removable
            .cmp(&b.is_removable)
            .then_with(|| b.is_system.cmp(&a.is_system))
            .then_with(|| a.mount_point.len().cmp(&b.mount_point.len()))
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });

    let mut seen_backing_devs: std::collections::HashSet<(String, String, u64)> =
        std::collections::HashSet::new();
    drives.retain(|d| {
        if d.name.starts_with("/dev/") && d.total_space > 0 {
            let key = (
                d.name.clone(),
                d.file_system.to_lowercase(),
                d.total_space,
            );
            return seen_backing_devs.insert(key);
        }
        true
    });

    drives.sort_by(|a, b| {
        a.is_removable
            .cmp(&b.is_removable)
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });

    drives
}

pub fn list_directory_entries(target_path: &str) -> Result<Vec<DirectoryEntry>, String> {
    let path = Path::new(target_path);
    if !path.exists() {
        return Err(format!("Target path does not exist: {}", target_path));
    }

    if !path.is_dir() {
        return Err(format!("Target path is not a directory: {}", target_path));
    }

    let mut entries = Vec::new();

    for entry in fs::read_dir(path).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let entry_path: PathBuf = entry.path();
        let name = entry
            .file_name()
            .to_string_lossy()
            .to_string();

        let file_type = entry.file_type().map_err(|err| err.to_string())?;
        let is_directory = file_type.is_dir();
        let size = if is_directory {
            0
        } else {
            entry
                .metadata()
                .map(|meta| crate::services::scanner::file_physical_size(&entry_path, &meta))
                .unwrap_or(0)
        };

        entries.push(DirectoryEntry {
            name,
            path: entry_path.to_string_lossy().to_string(),
            is_directory,
            size,
        });
    }

    entries.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| b.is_directory.cmp(&a.is_directory))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

pub fn has_full_disk_access() -> bool {
    crate::platform::has_full_disk_access()
}

pub fn get_user_folders(app: &tauri::AppHandle) -> Vec<UserFolder> {
    crate::platform::get_user_folders(app)
}

pub fn assemble_user_folders(standard_paths: Vec<(String, PathBuf)>) -> Vec<UserFolder> {
    let mut all_paths = Vec::new();
    // Add standard ones that exist
    for (name, path) in standard_paths.clone() {
        if path.exists() && path.is_dir() {
            all_paths.push((name, path));
        }
    }

    // Scan home directory for all other non-hidden directories
    let home_res = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from);

    if let Ok(home_path) = home_res {
        if let Ok(entries) = fs::read_dir(&home_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if let Some(name_str) = path.file_name().and_then(|n| n.to_str()) {
                        // Skip hidden directories (starting with '.') and Library system folder
                        if name_str.starts_with('.') || name_str.eq_ignore_ascii_case("Library") {
                            continue;
                        }
                        // Skip if it's already in the standard paths
                        let is_standard = standard_paths.iter().any(|(_, sp)| {
                            if let (Ok(p1), Ok(p2)) = (path.canonicalize(), sp.canonicalize()) {
                                p1 == p2
                            } else {
                                false
                            }
                        });
                        if !is_standard {
                            all_paths.push((name_str.to_string(), path));
                        }
                    }
                }
            }
        }
    }

    collect_user_folders(all_paths)
}

pub fn collect_user_folders(all_paths: Vec<(String, PathBuf)>) -> Vec<UserFolder> {
    all_paths
        .into_par_iter()
        .map(|(name, path_buf)| {
            UserFolder {
                name,
                path: path_buf.to_string_lossy().to_string(),
                exists: true,
                size: None,
            }
        })
        .collect()
}

pub fn get_dir_size_parallel(path: &Path) -> u64 {
    crate::services::scanner::fast_dir_size(path)
}

#[allow(unused_variables)]
fn get_disk_smart_status(mount_point: &str) -> String {
    crate::platform::get_disk_smart_status(mount_point)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_keeps_external_and_secondary_volumes_while_filtering_system_volumes() {
        assert!(should_keep_mount("/", "apfs", 500_000_000_000, false, "macos"));
        assert!(should_keep_mount("/Volumes/Samsung T7", "apfs", 1_000_000_000_000, false, "macos"));
        assert!(should_keep_mount("/Volumes/USB_STICK", "exfat", 64_000_000_000, true, "macos"));
        assert!(!should_keep_mount("/System/Volumes/Data", "apfs", 500_000_000_000, false, "macos"));
        assert!(!should_keep_mount("/System/Volumes/VM", "apfs", 500_000_000_000, false, "macos"));
    }

    #[test]
    fn linux_keeps_secondary_internal_disks_and_pendrives() {
        assert!(should_keep_mount("/", "ext4", 500_000_000_000, false, "linux"));
        assert!(should_keep_mount("/data", "ext4", 2_000_000_000_000, false, "linux"));
        assert!(should_keep_mount("/home", "btrfs", 1_000_000_000_000, false, "linux"));
        assert!(should_keep_mount("/run/media/user/USB", "vfat", 32_000_000_000, true, "linux"));
        assert!(!should_keep_mount("/boot/efi", "vfat", 512_000_000, false, "linux"));
        assert!(!should_keep_mount("/tmp", "tmpfs", 8_000_000_000, false, "linux"));
    }

    #[test]
    fn windows_keeps_all_drive_letters_and_usb_drives() {
        assert!(should_keep_mount("C:\\", "ntfs", 500_000_000_000, false, "windows"));
        assert!(should_keep_mount("D:\\", "ntfs", 2_000_000_000_000, false, "windows"));
        assert!(should_keep_mount("E:\\", "exfat", 64_000_000_000, true, "windows"));
    }
}

