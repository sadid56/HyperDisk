use crate::models::{InstalledApp, RemoveSafetyReport};
use std::collections::HashSet;
use std::path::PathBuf;

pub fn get_installed_apps(app: &tauri::AppHandle) -> Vec<InstalledApp> {
    crate::platform::collect_installed_apps(app)
}

pub fn find_running_processes_for_app(
    paths: &[String],
    app_name: &str,
    bundle_id: &str,
) -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let name_lower = app_name.trim().to_lowercase();
    let bid_lower = bundle_id.trim().to_lowercase();
    let mut matched = Vec::new();
    let mut seen = HashSet::new();

    let target_roots: Vec<PathBuf> = paths
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .collect();

    for (pid, proc_) in sys.processes() {
        let proc_name = proc_.name().to_string_lossy().to_string();
        let proc_lower = proc_name.to_lowercase();

        let hit_exe = proc_.exe().is_some_and(|exe| {
            target_roots.iter().any(|root| exe.starts_with(root))
                || (!bid_lower.is_empty() && exe.to_string_lossy().to_lowercase().contains(&bid_lower))
        });

        let hit_name = name_lower.len() >= 3
            && (proc_lower == name_lower
                || proc_lower == format!("{}.exe", name_lower)
                || proc_lower.starts_with(&format!("{} ", name_lower)));

        if (hit_exe || hit_name) && seen.insert(proc_name.clone()) {
            matched.push(format!("{} (PID {})", proc_name, pid));
        }
    }

    matched
}

pub fn get_app_remove_safety(
    paths: Vec<String>,
    app_name: String,
    bundle_id: String,
) -> RemoveSafetyReport {
    crate::platform::check_app_remove_safety(&paths, &app_name, &bundle_id)
}
