use crate::models::{CleanupResult, SystemDrive};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn get_disk_smart_status(_mount_point: &str) -> String {
    "Unknown".to_string()
}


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


pub fn is_platform_pseudo_filesystem(normalized: &str) -> bool {
    if let Ok(contents) = fs::read_to_string("/proc/filesystems") {
        for line in contents.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(tag), Some(fs_name)) = (parts.next(), parts.next()) {
                if tag == "nodev"
                    && fs_name.eq_ignore_ascii_case(normalized)
                    && !matches!(
                        normalized,
                        "btrfs"
                            | "zfs"
                            | "fuse"
                            | "fuseblk"
                            | "nfs"
                            | "nfs4"
                            | "cifs"
                            | "smb3"
                            | "sshfs"
                            | "9p"
                    )
                {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_system_volume(mount: &str) -> bool {
    mount == "/"
}
