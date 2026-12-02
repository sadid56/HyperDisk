use std::path::Path;

const PROTECTED_SYSTEM_PATHS: &[&str] = &[
    "/",
    "/System",
    "/Library",
    "/Applications",
    "/bin",
    "/sbin",
    "/usr",
    "/var",
    "/var/log",
    "/var/crash",
    "/private",
    "/dev",
    "/proc",
    "/sys",
    "/etc",
    "/tmp",
    "/boot",
    "C:\\",
    "C:\\Windows",
    "C:\\Windows\\Logs",
    "C:\\Users",
    "C:\\$Recycle.Bin",
    "C:\\Program Files",
    "C:\\Program Files (x86)",
    "C:\\System Volume Information",
];

// Immutable OS directories where deleting any child/descendant can break system integrity.
// Note: Do NOT include "/var", "/private", or "/tmp" here because user/app temp dirs
// (such as macOS /var/folders/... and std::env::temp_dir()) reside under them.
// Note: Do NOT include "C:\\Program Files" or "C:\\Program Files (x86)" here—only the
// root folders themselves (in PROTECTED_SYSTEM_PATHS) are immutable, not individual app subfolders.
const PROTECTED_SYSTEM_PREFIXES: &[&str] = &[
    "/System",
    "/bin",
    "/sbin",
    "/usr/bin",
    "/usr/sbin",
    "/usr/lib",
    "/dev",
    "/proc",
    "/sys",
    "/etc",
    "/boot",
    "C:\\Windows",
    "C:\\System Volume Information",
];

pub fn normalize_path(path_str: &str) -> String {
    let raw = path_str.trim().replace('\\', "/").to_lowercase();
    if raw.is_empty() {
        return String::new();
    }

    let bytes = raw.as_bytes();
    let is_unix_root = bytes[0] == b'/';
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    let (root_prefix, rest) = if has_drive {
        (&raw[..2], raw[2..].trim_start_matches('/'))
    } else if is_unix_root {
        ("/", &raw[1..])
    } else {
        ("", raw.as_str())
    };

    let mut segments: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if segments.last().is_some_and(|&last| last != "..") {
                    segments.pop();
                } else if root_prefix.is_empty() {
                    segments.push("..");
                }
            }
            _ => segments.push(seg),
        }
    }

    if has_drive {
        if segments.is_empty() {
            root_prefix.to_string()
        } else {
            format!("{}/{}", root_prefix, segments.join("/"))
        }
    } else if is_unix_root {
        if segments.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", segments.join("/"))
        }
    } else {
        segments.join("/")
    }
}

fn matches_protected_prefix(target: &str, prefix_raw: &str) -> bool {
    let prefix = normalize_path(prefix_raw);
    if prefix.is_empty() || prefix == "/" {
        return target == prefix;
    }
    target == prefix || target.starts_with(&format!("{}/", prefix))
}

pub fn is_protected_system_path(target_path: &str) -> bool {
    let target = normalize_path(target_path);
    if target.is_empty() {
        return true;
    }

    // Protect any Windows drive root (e.g. "c:", "d:", "e:")
    let bytes = target.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }

    if PROTECTED_SYSTEM_PATHS
        .iter()
        .any(|&prot| normalize_path(prot) == target)
    {
        return true;
    }

    if PROTECTED_SYSTEM_PREFIXES
        .iter()
        .any(|&pref| matches_protected_prefix(&target, pref))
    {
        return true;
    }

    if let Some(sys_drive) = std::env::var("SystemDrive")
        .ok()
        .map(|s| s.trim().trim_end_matches(['\\', '/']).to_string())
        .filter(|s| !s.is_empty())
    {
        let drive_exact = [
            format!("{}/", sys_drive),
            format!("{}/Users", sys_drive),
            format!("{}/$Recycle.Bin", sys_drive),
            format!("{}/Windows/Logs", sys_drive),
        ];
        if drive_exact.iter().any(|p| normalize_path(p) == target) {
            return true;
        }

        let drive_prefixes = [
            format!("{}/Windows", sys_drive),
            format!("{}/Program Files", sys_drive),
            format!("{}/Program Files (x86)", sys_drive),
            format!("{}/System Volume Information", sys_drive),
        ];
        if drive_prefixes
            .iter()
            .any(|p| matches_protected_prefix(&target, p))
        {
            return true;
        }
    }

    if let Some(cache_dir) = dirs::cache_dir() {
        if normalize_path(&cache_dir.to_string_lossy()) == target {
            return true;
        }
    }

    if let Some(data_local) = dirs::data_local_dir() {
        if normalize_path(&data_local.to_string_lossy()) == target {
            return true;
        }
    }

    if [dirs::document_dir(), dirs::desktop_dir(), dirs::download_dir(), dirs::picture_dir(),
        dirs::video_dir(), dirs::audio_dir()].into_iter().flatten().any(|path| normalize_path(&path.to_string_lossy()) == target) {
        return true;
    }
    if let Some(home) = dirs::home_dir() {
        let home_norm = normalize_path(&home.to_string_lossy());
        if target == home_norm {
            return true;
        }
        let user_roots = [
            "Library",
            "Documents",
            "Desktop",
            "Downloads",
            "Pictures",
            "Movies",
            "Music",
        ];
        if user_roots.iter().any(|sub| {
            let p = normalize_path(&home.join(sub).to_string_lossy());
            target == p
        }) {
            return true;
        }
    }

    false
}

pub fn delete_item(target_path: &str) -> Result<(), String> {
    if is_protected_system_path(target_path) {
        return Err(format!(
            "Cannot move system directory to Trash: {}",
            target_path
        ));
    }

    let path = Path::new(target_path);
    if !path.exists() {
        return Err(format!("Target path does not exist: {}", target_path));
    }

    trash::delete(path).map_err(|e| format!("Failed to move to trash: {}", e))
}

pub fn reveal_in_folder(target_path: &str) -> Result<(), String> {
    let path = Path::new(target_path);
    if !path.exists() {
        return Err(format!("Target path does not exist: {}", target_path));
    }

    crate::platform::reveal_in_folder(target_path)
}

#[cfg(test)]
mod tests {
    use super::{is_protected_system_path, normalize_path};

    #[test]
    fn protects_critical_os_and_user_root_paths() {
        assert!(is_protected_system_path("/"));
        assert!(is_protected_system_path("/System"));
        assert!(is_protected_system_path("/System/Library"));
        assert!(is_protected_system_path("/System/Library/.."));
        assert!(is_protected_system_path("/Library"));
        assert!(is_protected_system_path("/etc/passwd"));
        assert!(is_protected_system_path("/var/log"));
        assert!(is_protected_system_path("/var/crash/"));

        assert!(is_protected_system_path("C:\\"));
        assert!(is_protected_system_path("C:\\Windows"));
        assert!(is_protected_system_path("C:\\Windows\\System32"));
        assert!(is_protected_system_path("C:\\Windows\\System32\\..\\"));
        assert!(is_protected_system_path("C:\\Windows\\Logs"));
        assert!(is_protected_system_path("C:\\$Recycle.Bin"));
        assert!(is_protected_system_path("C:\\Users"));

        if let Some(home) = dirs::home_dir() {
            assert!(is_protected_system_path(&home.to_string_lossy()));
            assert!(is_protected_system_path(&home.join("Documents").to_string_lossy()));
            assert!(is_protected_system_path(&home.join("Library").to_string_lossy()));

            let cache_sub = home.join("Library/Caches/com.example.app");
            assert!(!is_protected_system_path(&cache_sub.to_string_lossy()));
        }

        let safe_tmp = std::env::temp_dir().join("hyperdisk_safe_sub");
        assert!(!is_protected_system_path(&safe_tmp.to_string_lossy()));
        assert_eq!(normalize_path("C:\\Windows\\System32\\..\\"), "c:/windows");
    }
}
