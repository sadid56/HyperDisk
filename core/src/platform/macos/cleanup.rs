use crate::services::tools::cleanup::{
    collect_dir_children, collect_dir_children_filtered, is_installer_file, is_tree_older_than_hours,
    CleanupEnv,
};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn default_cache_and_data_dirs(home: &Path) -> (PathBuf, PathBuf) {
    (
        home.join("Library/Caches"),
        home.join("Library/Application Support"),
    )
}

pub fn is_protected_cache_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.starts_with("com.apple.") {
        return true;
    }
    matches!(
        lower.as_str(),
        "cloudkit"
            | "familycircle"
            | "geoservices"
            | "metadata"
            | "passkit"
            | "com.hyperdisk"
            | "google"
            | "bravesoftware"
            | "microsoft edge"
            | "firefox"
            | "homebrew"
            | "pip"
            | "yarn"
            | "pnpm"
            | "composer"
            | "go-build"
            | "cocoapods"
    )
}

pub fn collect_targets(
    env: &CleanupEnv,
    id: &str,
    has_fda: bool,
    excluded_browsers: &HashSet<OsString>,
    out: &mut Vec<PathBuf>,
) {
    match id {
        "trash" => {
            if has_fda {
                collect_dir_children(&env.home.join(".Trash"), out);
            }
        }
        "caches" => {
            if has_fda {
                collect_dir_children_filtered(&env.cache_dir, out, |p, name| {
                    let top_excluded = p
                        .file_name()
                        .map(|n| excluded_browsers.contains(n))
                        .unwrap_or(false);
                    !top_excluded
                        && !is_protected_cache_name(name)
                        && is_tree_older_than_hours(p, 24)
                });
            }
        }
        "gpu_shader_caches" => {
            if has_fda {
                collect_dir_children(&env.cache_dir.join("com.valvesoftware.steam"), out);
                collect_dir_children(
                    &env.home
                        .join("Library/Application Support/Steam/steamapps/shadercache"),
                    out,
                );
            }
        }
        "dev_caches" => {
            if has_fda {
                collect_dir_children(&env.cache_dir.join("pnpm"), out);
                collect_dir_children(&env.cache_dir.join("composer"), out);
                if env.go_cache.is_none() {
                    collect_dir_children(&env.cache_dir.join("go-build"), out);
                }
                collect_dir_children(
                    &env.home.join("Library/Developer/Xcode/DerivedData"),
                    out,
                );
                collect_dir_children(&env.cache_dir.join("CocoaPods"), out);
            }
        }
        "package_caches" => {
            if env.pip_cache.is_none() {
                collect_dir_children(&env.home.join(".cache/pip"), out);
                if has_fda {
                    collect_dir_children(&env.cache_dir.join("pip"), out);
                }
            }
            if env.yarn_cache.is_none() && has_fda {
                collect_dir_children(&env.cache_dir.join("Yarn"), out);
            }
            if let Some(brew) = &env.brew_cache {
                collect_dir_children(brew, out);
            } else if has_fda {
                collect_dir_children(&env.cache_dir.join("Homebrew"), out);
            }
        }
        "system_logs" => {
            if has_fda {
                collect_dir_children_filtered(&env.home.join("Library/Logs"), out, |p, name| {
                    name != "DiagnosticReports" && is_tree_older_than_hours(p, 24)
                });
            }
        }
        "crash_reports" => {
            if has_fda {
                collect_dir_children(&env.home.join("Library/Logs/DiagnosticReports"), out);
            }
        }
        "downloads" if has_fda => {
            if let Some(dl) = &env.downloads_dir {
                collect_dir_children_filtered(dl, out, |p, _| is_installer_file(p));
            }
        }
        _ => {}
    }
}
