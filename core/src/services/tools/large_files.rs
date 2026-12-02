use super::{collect_scanned_files, ScannedFileMeta};
use crate::models::LargeFile;

pub fn get_large_files(app: &tauri::AppHandle) -> Vec<LargeFile> {
    get_large_files_in(app, None, None)
}

pub fn get_large_files_in(
    app: &tauri::AppHandle,
    target_path: Option<&str>,
    min_size_bytes: Option<u64>,
) -> Vec<LargeFile> {
    let threshold = min_size_bytes.unwrap_or(1_000_000);
    let mut files: Vec<ScannedFileMeta> = collect_scanned_files(app, target_path)
        .into_iter()
        .filter(|f| f.physical_size >= threshold)
        .collect();

    files.sort_by_key(|item| std::cmp::Reverse(item.physical_size));
    files.truncate(60);

    files
        .into_iter()
        .map(|f| {
            let ext = f
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let file_type = match ext.to_lowercase().as_str() {
                "dmg" | "iso" | "pkg" | "exe" | "msi" | "deb" | "rpm" | "appimage" => "Installer",
                "zip" | "tar" | "gz" | "rar" | "7z" | "xip" | "bz2" | "xz" => "Archive",
                "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" => "Video",
                "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" => "Audio",
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "tiff" | "raw" | "psd" => {
                    "Image"
                }
                "pdf" | "doc" | "docx" | "xlsx" | "pptx" | "csv" | "pages" => "Document",
                _ => "File",
            }
            .to_string();

            LargeFile {
                name: f.name,
                path: f.path.to_string_lossy().to_string(),
                size: f.physical_size,
                file_type,
            }
        })
        .collect()
}
