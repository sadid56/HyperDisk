use crate::services::tools::cleanup::{
    collect_dir_children, collect_dir_children_filtered, is_installer_file, is_tree_older_than_hours,
    is_windows_thumbcache_file, CleanupEnv,
};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_cache_and_data_dirs(home: &Path) -> (PathBuf, PathBuf) {
    (
        home.join("AppData").join("Local"),
        home.join("AppData").join("Local"),
    )
}

fn recycle_bin_root(drive: &str) -> PathBuf {
    let trimmed = drive.trim().trim_end_matches(['\\', '/']);
    if trimmed.ends_with(':') {
        PathBuf::from(format!("{}\\", trimmed)).join("$Recycle.Bin")
    } else {
        PathBuf::from(trimmed).join("$Recycle.Bin")
    }
}

pub fn collect_targets(
    env: &CleanupEnv,
    id: &str,
    _has_fda: bool,
    _excluded_browsers: &HashSet<OsString>,
    out: &mut Vec<PathBuf>,
) {
    match id {
        "trash" => {
            for drive in &env.windows_drives {
                let recycle = recycle_bin_root(drive);
                if let Ok(sid_dirs) = fs::read_dir(&recycle) {
                    for sid in sid_dirs.filter_map(Result::ok) {
                        let is_real_dir = sid
                            .file_type()
                            .map(|ft| !ft.is_symlink() && ft.is_dir())
                            .unwrap_or(false);
                        if is_real_dir {
                            collect_dir_children(&sid.path(), out);
                        }
                    }
                }
            }
        }
        "caches" => {
            if let Some(tmp) = &env.temp_dir {
                collect_dir_children_filtered(tmp, out, |p, _| is_tree_older_than_hours(p, 24));
            }
            collect_dir_children(
                &env.data_local_dir
                    .join("Microsoft")
                    .join("Windows")
                    .join("INetCache"),
                out,
            );
        }
        "gpu_shader_caches" => {
            for dir in [
                env.data_local_dir.join("D3DSCache"),
                env.data_local_dir.join("NVIDIA").join("DXCache"),
                env.data_local_dir.join("NVIDIA").join("GLCache"),
                env.data_local_dir.join("AMD").join("DxCache"),
                env.data_local_dir.join("Steam").join("htmlcache").join("Cache"),
            ] {
                collect_dir_children(&dir, out);
            }
        }
        "dev_caches" => {
            if env.npm_cache.is_none() {
                collect_dir_children(&env.data_local_dir.join("npm-cache"), out);
            }
            collect_dir_children(&env.data_local_dir.join("pnpm-cache"), out);
            collect_dir_children(&env.data_local_dir.join("Composer"), out);
            if env.go_cache.is_none() {
                collect_dir_children(&env.cache_dir.join("go-build"), out);
            }
        }
        "package_caches" => {
            if env.pip_cache.is_none() {
                collect_dir_children(&env.data_local_dir.join("pip").join("cache"), out);
            }
            if env.yarn_cache.is_none() {
                collect_dir_children(&env.data_local_dir.join("Yarn").join("Cache"), out);
            }
        }
        "thumbnail_caches" => {
            collect_dir_children_filtered(
                &env.data_local_dir
                    .join("Microsoft")
                    .join("Windows")
                    .join("Explorer"),
                out,
                |p, _| is_windows_thumbcache_file(p),
            );
        }
        "system_logs" => {
            let wer = env
                .data_local_dir
                .join("Microsoft")
                .join("Windows")
                .join("WER");
            collect_dir_children(&wer.join("ReportArchive"), out);
            collect_dir_children(&wer.join("ReportQueue"), out);
        }
        "crash_reports" => {
            collect_dir_children(&env.data_local_dir.join("CrashDumps"), out);
        }
        "downloads" => {
            if let Some(dl) = &env.downloads_dir {
                collect_dir_children_filtered(dl, out, |p, _| is_installer_file(p));
            }
        }
        _ => {}
    }
}
