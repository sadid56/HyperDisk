use std::sync::Mutex;

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug)]
pub struct MonitorSettings {
    pub auto_start: bool,
    pub system_tray: bool,
    pub disk_monitor: bool,
}

impl Default for MonitorSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            system_tray: true,
            disk_monitor: true,
        }
    }
}

pub struct MonitorState {
    pub settings: Mutex<MonitorSettings>,
}

impl Default for MonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl MonitorState {
    pub fn new() -> Self {
        Self {
            settings: Mutex::new(MonitorSettings::default()),
        }
    }
}

fn send_notification(_app: &tauri::AppHandle, summary: &str, body: &str) {
    crate::platform::send_notification(summary, body);
}

pub async fn run_disk_space_check(app: &tauri::AppHandle) -> Result<(), String> {
    let drives = crate::services::get_system_drives();
    let primary = drives.iter().find(|drive| drive.is_system);

    if let Some(drive) = primary {
        let total = drive.total_space;
        let free = drive.available_space;
        if total > 0 {
            let pct = (free as f64 / total as f64) * 100.0;
            // Send warning if drive space is below 10% OR under 5 GB (5,000,000,000 bytes)
            if pct < 10.0 || free < 5_000_000_000 {
                let free_gb = free as f64 / 1_000_000_000.0;
                send_notification(
                    app,
                    "Low Disk Space Alert",
                    &format!(
                        "Your main disk is running low on space! Only {:.1} GB ({:.1}%) remaining. Open HyperDisk to clean up junk.",
                        free_gb, pct
                    ),
                );
            }
        }
    }
    Ok(())
}
