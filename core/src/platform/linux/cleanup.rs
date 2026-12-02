use crate::services::tools::cleanup::{
    collect_dir_children, collect_dir_children_filtered, is_installer_file, is_tree_older_than_hours,
    CleanupEnv,
};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_cache_and_data_dirs(home: &Path) -> (PathBuf, PathBuf) {
    (home.join(".cache"), home.join(".local/share"))
}

pub fn is_protected_cache_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "thumbnails"
            | "mozilla"
            | "google-chrome"
            | "chromium"
            | "bravesoftware"
            | "pip"
            | "yarn"
            | "pnpm"
            | "composer"
            | "go-build"
            | "huggingface"
            | "torch"
            | "ollama"
            | "mesa_shader_cache"
            | "mesa_shader_cache_db"
            | "fontconfig"
            | "dconf"
            | "pipewire"
            | "pulse"
            | "gstreamer-1.0"
            | "flatpak"
            | "paru"
            | "yay"
            | "nvidia"
            | "radv_builtin_shaders"
            | "logs"
            | "crash"
    )
}

pub fn collect_targets(
    env: &CleanupEnv,
    id: &str,
    _has_fda: bool,
    excluded_browsers: &HashSet<OsString>,
    out: &mut Vec<PathBuf>,
) {
    match id {
        "trash" => {
            collect_dir_children(&env.data_local_dir.join("Trash/files"), out);
        }
        "caches" => {
            collect_dir_children_filtered(&env.cache_dir, out, |p, name| {
                let top_excluded = p
                    .file_name()
                    .map(|n| excluded_browsers.contains(n))
                    .unwrap_or(false);
                !top_excluded && !is_protected_cache_name(name) && is_tree_older_than_hours(p, 24)
            });

            let flatpak_apps = env.home.join(".var/app");
            if let Ok(apps) = fs::read_dir(&flatpak_apps) {
                for app_entry in apps.filter_map(Result::ok) {
                    let is_real_dir = app_entry
                        .file_type()
                        .map(|ft| !ft.is_symlink() && ft.is_dir())
                        .unwrap_or(false);
                    if !is_real_dir {
                        continue;
                    }
                    let app_cache = app_entry.path().join("cache");
                    collect_dir_children_filtered(&app_cache, out, |p, name| {
                        !is_protected_cache_name(name) && is_tree_older_than_hours(p, 24)
                    });
                }
            }
        }
        "gpu_shader_caches" => {
            for dir in [
                env.cache_dir.join("mesa_shader_cache"),
                env.cache_dir.join("mesa_shader_cache_db"),
                env.cache_dir.join("nvidia").join("GLCache"),
                env.cache_dir.join("radv_builtin_shaders"),
                env.data_local_dir
                    .join("Steam")
                    .join("steamapps")
                    .join("shadercache"),
            ] {
                collect_dir_children(&dir, out);
            }
        }
        "dev_caches" => {
            collect_dir_children(&env.cache_dir.join("pnpm"), out);
            collect_dir_children(&env.cache_dir.join("composer"), out);
            if env.go_cache.is_none() {
                collect_dir_children(&env.cache_dir.join("go-build"), out);
            }
        }
        "package_caches" => {
            if env.pip_cache.is_none() {
                collect_dir_children(&env.cache_dir.join("pip"), out);
            }
            if env.yarn_cache.is_none() {
                collect_dir_children(&env.cache_dir.join("yarn"), out);
                collect_dir_children(&env.cache_dir.join("paru"), out);
                collect_dir_children(&env.cache_dir.join("yay"), out);
            }
        }
        "thumbnail_caches" => {
            collect_dir_children(&env.cache_dir.join("thumbnails"), out);
        }
        "system_logs" => {
            collect_dir_children(&env.cache_dir.join("logs"), out);
        }
        "crash_reports" => {
            collect_dir_children(&env.cache_dir.join("crash"), out);
        }
        "downloads" => {
            if let Some(dl) = &env.downloads_dir {
                collect_dir_children_filtered(dl, out, |p, _| is_installer_file(p));
            }
        }
        _ => {}
    }
}
