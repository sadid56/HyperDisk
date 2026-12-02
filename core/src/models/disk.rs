use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiskSpaceInfo {
    pub total: u64,
    pub available: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SystemDrive {
    pub is_system: bool,
    pub name: String,
    pub mount_point: String,
    pub total_space: u64,
    pub available_space: u64,
    pub file_system: String,
    pub is_removable: bool,
    pub is_read_only: bool,
    pub smart_status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserFolder {
    pub name: String,
    pub path: String,
    pub exists: bool,
    pub size: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PagedCleanupDetails {
    pub items: Vec<DirectoryEntry>,
    pub total: usize,
    pub has_more: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LargeFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub file_type: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CleanupSuggestion {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub size: u64,
    pub safety: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub deleted_count: usize,
    pub skipped_count: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DuplicateGroup {
    pub name: String,
    pub size: u64,
    pub count: u32,
    pub total_waste: u64,
    pub paths: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AppLeftover {
    pub path: String,
    pub kind: String,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    pub bundle_id: String,
    pub app_size: u64,
    pub leftovers: Vec<AppLeftover>,
    pub leftover_size: u64,
    pub is_orphan: bool,
    pub can_uninstall: bool,
    pub is_system_app: bool,
    pub safety: String,
    pub safety_reason: String,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RemoveSafetyReport {
    pub blocked: bool,
    pub block_reasons: Vec<String>,
    pub warnings: Vec<String>,
    pub running_processes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DevBloatItem {
    pub name: String,
    pub project_name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub days_old: u64,
}
