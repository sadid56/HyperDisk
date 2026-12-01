use super::duplicates::{full_file_hash, partial_file_hash};
use super::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let unique = format!(
            "hyperdisk_cleanup_test_{}_{}_{}",
            label,
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_old(path: &Path, hours_ago: u64) {
    let old_time = SystemTime::now() - Duration::from_secs(hours_ago * 3600);
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(old_time);
    }
}

#[cfg(unix)]
fn make_dir_old(path: &Path, hours_ago: u64) {
    let old_time = SystemTime::now() - Duration::from_secs(hours_ago * 3600);
    if let Ok(dir) = fs::File::open(path) {
        let _ = dir.set_modified(old_time);
    }
}

#[test]
fn safe_remove_path_unlinks_symlink_without_deleting_target() {
    let guard = TempDirGuard::new("symlink");
    let target_dir = guard.0.join("important_user_dir");
    fs::create_dir_all(&target_dir).unwrap();
    let secret_file = target_dir.join("keep_me.txt");
    fs::write(&secret_file, b"important").unwrap();

    let link_path = guard.0.join("cache_symlink");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target_dir, &link_path).unwrap();
    #[cfg(windows)]
    if let Err(err) = std::os::windows::fs::symlink_dir(&target_dir, &link_path) {
        // Windows blocks symlink creation without Developer Mode or elevation (ERROR_PRIVILEGE_NOT_HELD).
        if err.raw_os_error() == Some(1314) {
            return;
        }
        panic!("failed to create symlink_dir: {}", err);
    }

    let freed = safe_remove_path(&link_path).unwrap();
    assert_eq!(freed, 0);
    assert!(
        fs::symlink_metadata(&link_path).is_err(),
        "symlink should be removed"
    );
    assert!(secret_file.exists(), "target file must remain untouched");
}

#[test]
fn safe_remove_path_rejects_protected_system_paths() {
    assert!(safe_remove_path(Path::new("/")).is_err());
    assert!(safe_remove_path(Path::new("/System/Library")).is_err());
    assert!(safe_remove_path(Path::new("/var/log")).is_err());
    assert!(safe_remove_path(Path::new("C:\\Windows\\System32")).is_err());
    assert!(safe_remove_path(Path::new("C:\\Windows\\Logs")).is_err());
    assert!(safe_remove_path(Path::new("C:\\$Recycle.Bin")).is_err());
}

#[test]
fn macos_caches_exclude_apple_and_fresh_files() {
    let guard = TempDirGuard::new("macos_caches");
    let caches = guard.0.join("Library/Caches");
    fs::create_dir_all(&caches).unwrap();

    let apple_cache = caches.join("com.apple.Safari");
    let cloudkit = caches.join("CloudKit");
    let geoservices = caches.join("GeoServices");
    let old_third_party = caches.join("old_third_party.cache");
    let fresh_third_party = caches.join("fresh_third_party.cache");

    fs::create_dir_all(&apple_cache).unwrap();
    fs::create_dir_all(&cloudkit).unwrap();
    fs::create_dir_all(&geoservices).unwrap();
    fs::write(&old_third_party, b"old").unwrap();
    fs::write(&fresh_third_party, b"fresh").unwrap();

    make_old(&old_third_party, 48);

    let env = CleanupEnv::for_test("macos", guard.0.clone());
    let targets = collect_cleanup_targets_with_env(&env, "caches", true);
    assert!(targets.contains(&old_third_party));
    assert!(!targets.contains(&fresh_third_party));
    assert!(!targets.contains(&apple_cache));
    assert!(!targets.contains(&cloudkit));
    assert!(!targets.contains(&geoservices));
}

#[test]
fn linux_caches_and_trash_respect_safety_rules() {
    let guard = TempDirGuard::new("linux_rules");
    let cache = guard.0.join(".cache");
    fs::create_dir_all(cache.join("huggingface")).unwrap();
    fs::create_dir_all(cache.join("ollama")).unwrap();
    fs::create_dir_all(cache.join("mesa_shader_cache")).unwrap();
    fs::create_dir_all(cache.join("fontconfig")).unwrap();

    let old_misc = cache.join("old_app_cache.tmp");
    fs::write(&old_misc, b"tmp").unwrap();
    make_old(&old_misc, 48);

    let env = CleanupEnv::for_test("linux", guard.0.clone());
    let cache_targets = collect_cleanup_targets_with_env(&env, "caches", true);
    assert!(cache_targets.contains(&old_misc));
    assert!(!cache_targets.contains(&cache.join("huggingface")));
    assert!(!cache_targets.contains(&cache.join("ollama")));
    assert!(!cache_targets.contains(&cache.join("mesa_shader_cache")));
    assert!(!cache_targets.contains(&cache.join("fontconfig")));

    let trash_file = guard.0.join(".local/share/Trash/files/deleted.txt");
    let trash_info = guard.0.join(".local/share/Trash/info/deleted.txt.trashinfo");
    fs::create_dir_all(trash_file.parent().unwrap()).unwrap();
    fs::create_dir_all(trash_info.parent().unwrap()).unwrap();
    fs::write(&trash_file, b"x").unwrap();
    fs::write(&trash_info, b"y").unwrap();

    let trash_targets = collect_cleanup_targets_with_env(&env, "trash", true);
    assert_eq!(trash_targets, vec![trash_file]);
    assert!(!trash_targets.contains(&trash_info));

    let user_log = guard.0.join(".cache/logs/app.log");
    let user_crash = guard.0.join(".cache/crash/dump.dmp");
    fs::create_dir_all(user_log.parent().unwrap()).unwrap();
    fs::create_dir_all(user_crash.parent().unwrap()).unwrap();
    fs::write(&user_log, b"l").unwrap();
    fs::write(&user_crash, b"c").unwrap();

    let log_targets = collect_cleanup_targets_with_env(&env, "system_logs", true);
    let crash_targets = collect_cleanup_targets_with_env(&env, "crash_reports", true);
    assert_eq!(log_targets, vec![user_log]);
    assert_eq!(crash_targets, vec![user_crash]);
}

#[test]
fn linux_paired_trash_preserves_trashinfo_on_failure_and_removes_on_success() {
    let guard = TempDirGuard::new("linux_paired_trash");
    let trash_files = guard.0.join("Trash/files");
    let trash_info = guard.0.join("Trash/info");
    fs::create_dir_all(&trash_files).unwrap();
    fs::create_dir_all(&trash_info).unwrap();

    let file_ok = trash_files.join("ok.txt");
    let info_ok = trash_info.join("ok.txt.trashinfo");
    fs::write(&file_ok, b"hello").unwrap();
    fs::write(&info_ok, b"[Trash Info]").unwrap();

    let freed = remove_linux_trash_item(&file_ok, &trash_info).unwrap();
    assert_eq!(freed, 5);
    assert!(!file_ok.exists());
    assert!(!info_ok.exists());

    let missing_file = trash_files.join("locked.txt");
    let info_locked = trash_info.join("locked.txt.trashinfo");
    fs::write(&info_locked, b"[Trash Info]").unwrap();
    assert!(remove_linux_trash_item(&missing_file, &trash_info).is_err());
    assert!(info_locked.exists());
}

#[test]
fn windows_thumbnail_filter_only_matches_thumbcache_db() {
    let guard = TempDirGuard::new("win_thumbs");
    let explorer = guard
        .0
        .join("AppData")
        .join("Local")
        .join("Microsoft")
        .join("Windows")
        .join("Explorer");
    fs::create_dir_all(&explorer).unwrap();

    let thumb1 = explorer.join("thumbcache_256.db");
    let icon1 = explorer.join("iconcache_32.db");
    let tile = explorer.join("TileDataLayer");
    fs::write(&thumb1, b"thumb").unwrap();
    fs::write(&icon1, b"icon").unwrap();
    fs::create_dir_all(&tile).unwrap();

    let env = CleanupEnv::for_test("windows", guard.0.clone());
    let targets = collect_cleanup_targets_with_env(&env, "thumbnail_caches", true);
    assert_eq!(targets, vec![thumb1]);
    assert!(!targets.contains(&icon1));
    assert!(!targets.contains(&tile));
}

#[test]
fn windows_and_linux_shader_caches_are_discovered() {
    let guard = TempDirGuard::new("shader_caches");
    let win_env = CleanupEnv::for_test("windows", guard.0.clone());
    let dx_file = win_env.data_local_dir.join("D3DSCache/shader.bin");
    fs::create_dir_all(dx_file.parent().unwrap()).unwrap();
    fs::write(&dx_file, b"dx").unwrap();

    let win_targets = collect_cleanup_targets_with_env(&win_env, "gpu_shader_caches", true);
    assert!(win_targets.contains(&dx_file));

    let lin_env = CleanupEnv::for_test("linux", guard.0.clone());
    let mesa_file = lin_env.cache_dir.join("mesa_shader_cache/index");
    fs::create_dir_all(mesa_file.parent().unwrap()).unwrap();
    fs::write(&mesa_file, b"mesa").unwrap();

    let lin_targets = collect_cleanup_targets_with_env(&lin_env, "gpu_shader_caches", true);
    assert!(lin_targets.contains(&mesa_file));
}

#[test]
fn windows_recycle_bin_scans_multiple_drives() {
    let guard = TempDirGuard::new("win_multidrive");
    let drive_c = guard.0.join("drive_c");
    let drive_d = guard.0.join("drive_d");
    let item_c = drive_c.join("$Recycle.Bin/S-1-5-21-1/old_c.tmp");
    let item_d = drive_d.join("$Recycle.Bin/S-1-5-21-1/old_d.tmp");
    fs::create_dir_all(item_c.parent().unwrap()).unwrap();
    fs::create_dir_all(item_d.parent().unwrap()).unwrap();
    fs::write(&item_c, b"c").unwrap();
    fs::write(&item_d, b"d").unwrap();

    let mut env = CleanupEnv::for_test("windows", guard.0.clone());
    env.windows_drives = vec![
        drive_c.to_string_lossy().into_owned(),
        drive_d.to_string_lossy().into_owned(),
    ];

    let targets = collect_cleanup_targets_with_env(&env, "trash", true);
    assert!(targets.contains(&item_c));
    assert!(targets.contains(&item_d));
}

#[test]
fn downloads_filter_only_matches_installers_never_archives_or_docs() {
    let guard = TempDirGuard::new("downloads_filter");
    let dl = guard.0.join("Downloads");
    fs::create_dir_all(&dl).unwrap();

    let installers = [
        "app.dmg",
        "setup.pkg",
        "installer.exe",
        "update.msi",
        "pkg.deb",
        "pkg.rpm",
        "tool.AppImage",
    ];
    let keep_files = [
        "project_backup.zip",
        "archive.rar",
        "backup.7z",
        "source.tar.gz",
        "contract.pdf",
    ];

    for f in installers {
        fs::write(dl.join(f), b"inst").unwrap();
    }
    for f in keep_files {
        fs::write(dl.join(f), b"keep").unwrap();
    }

    let mut env = CleanupEnv::for_test("macos", guard.0.clone());
    env.downloads_dir = Some(dl.clone());
    let targets = collect_cleanup_targets_with_env(&env, "downloads", true);
    assert_eq!(targets.len(), installers.len());
    for f in installers {
        assert!(targets.contains(&dl.join(f)), "missing installer {}", f);
    }
    for f in keep_files {
        assert!(!targets.contains(&dl.join(f)), "must not include {}", f);
    }
}

#[test]
fn discovers_unlisted_chromium_and_gecko_browsers_dynamically() {
    let guard = TempDirGuard::new("dynamic_browsers");
    let env = CleanupEnv::for_test("macos", guard.0.clone());

    let custom_chromium_cache = env.cache_dir.join("MyCustomBrowser/Default/Cache");
    let custom_chromium_code = env.cache_dir.join("MyCustomBrowser/Profile 1/Code Cache");
    let custom_gecko_cache = env.cache_dir.join("ZenBrowser/Profiles/xyz.default/cache2");
    let unrelated_default_cache = env.cache_dir.join("RandomNonBrowserApp/Default/Cache");
    let unrelated_dir = env.cache_dir.join("SomeNonBrowserApp/Data");

    fs::create_dir_all(custom_chromium_cache.join("Cache_Data")).unwrap();
    fs::create_dir_all(custom_chromium_code.join("js")).unwrap();
    fs::write(env.cache_dir.join("MyCustomBrowser/Local State"), b"{}").unwrap();
    fs::create_dir_all(&custom_gecko_cache).unwrap();
    fs::create_dir_all(&unrelated_default_cache).unwrap();
    fs::create_dir_all(&unrelated_dir).unwrap();

    let targets = collect_cleanup_targets_with_env(&env, "browser_caches", true);
    assert!(targets.contains(&custom_chromium_cache));
    assert!(targets.contains(&custom_chromium_code));
    assert!(targets.contains(&custom_gecko_cache));
    assert!(!targets.contains(&unrelated_default_cache));
    assert!(!targets.contains(&unrelated_dir));
}

#[test]
fn caches_do_not_double_count_discovered_browsers() {
    let guard = TempDirGuard::new("no_double_count");
    let env = CleanupEnv::for_test("macos", guard.0.clone());

    let browser_dir = env.cache_dir.join("Vivaldi");
    let browser_cache = browser_dir.join("Default/Cache");
    let other_app_dir = env.cache_dir.join("OldThirdPartyApp.cache");

    fs::create_dir_all(browser_cache.join("Cache_Data")).unwrap();
    fs::write(&other_app_dir, b"old").unwrap();
    make_old(&other_app_dir, 48);

    let browser_targets = collect_cleanup_targets_with_env(&env, "browser_caches", true);
    let cache_targets = collect_cleanup_targets_with_env(&env, "caches", true);

    assert!(browser_targets.contains(&browser_cache));
    assert!(!cache_targets.contains(&browser_dir));
    assert!(cache_targets.contains(&other_app_dir));
}

#[test]
fn respects_custom_env_and_xdg_overrides() {
    let guard = TempDirGuard::new("env_overrides");
    let custom_cache = guard.0.join("custom_xdg_cache");
    let custom_data = guard.0.join("custom_xdg_data");
    let custom_cargo = guard.0.join("custom_cargo");
    let custom_go = guard.0.join("custom_go");
    let custom_pip = guard.0.join("custom_pip");

    let cargo_pkg = custom_cargo.join("registry/cache/crate-1.0.crate");
    let go_obj = custom_go.join("00/obj");
    let pip_wheel = custom_pip.join("pkg.whl");
    let trash_item = custom_data.join("Trash/files/old.txt");
    let misc_cache = custom_cache.join("misc_old.tmp");

    fs::create_dir_all(cargo_pkg.parent().unwrap()).unwrap();
    fs::create_dir_all(go_obj.parent().unwrap()).unwrap();
    fs::create_dir_all(pip_wheel.parent().unwrap()).unwrap();
    fs::create_dir_all(trash_item.parent().unwrap()).unwrap();
    fs::create_dir_all(&custom_cache).unwrap();

    fs::write(&cargo_pkg, b"c").unwrap();
    fs::write(&go_obj, b"g").unwrap();
    fs::write(&pip_wheel, b"p").unwrap();
    fs::write(&trash_item, b"t").unwrap();
    fs::write(&misc_cache, b"m").unwrap();
    make_old(&misc_cache, 48);

    let mut env = CleanupEnv::for_test("linux", guard.0.clone());
    env.cache_dir = custom_cache;
    env.data_local_dir = custom_data;
    env.cargo_home = custom_cargo;
    env.go_cache = Some(custom_go);
    env.pip_cache = Some(custom_pip);

    let dev_targets = collect_cleanup_targets_with_env(&env, "dev_caches", true);
    let pkg_targets = collect_cleanup_targets_with_env(&env, "package_caches", true);
    let trash_targets = collect_cleanup_targets_with_env(&env, "trash", true);
    let cache_targets = collect_cleanup_targets_with_env(&env, "caches", true);

    assert!(
        dev_targets.contains(&cargo_pkg.parent().unwrap().to_path_buf())
            || dev_targets.contains(&cargo_pkg)
    );
    assert!(
        dev_targets.contains(&go_obj.parent().unwrap().to_path_buf())
            || dev_targets.contains(&go_obj)
    );
    assert!(pkg_targets.contains(&pip_wheel));
    assert!(trash_targets.contains(&trash_item));
    assert!(cache_targets.contains(&misc_cache));
}

#[test]
fn collect_files_in_dir_skips_cyclic_symlinks_and_respects_depth() {
    let guard = TempDirGuard::new("collect_depth_symlink");
    let sub = guard.0.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let top_file = sub.join("normal.bin");
    fs::write(&top_file, b"hello").unwrap();

    #[cfg(unix)]
    std::os::unix::fs::symlink(&guard.0, sub.join("cycle_to_root")).unwrap();

    let mut deep_dir = guard.0.clone();
    for i in 0..=20 {
        deep_dir = deep_dir.join(format!("d{}", i));
    }
    fs::create_dir_all(&deep_dir).unwrap();
    let too_deep_file = deep_dir.join("too_deep.bin");
    fs::write(&too_deep_file, b"deep").unwrap();

    let mut files = Vec::new();
    collect_files_in_dir(&guard.0, 0, &mut files);

    assert!(files.iter().any(|(_, p, _, _)| p == &top_file));
    assert!(!files.iter().any(|(_, p, _, _)| p == &too_deep_file));
}

#[cfg(unix)]
#[test]
fn is_tree_older_than_hours_protects_dir_with_fresh_nested_file() {
    let guard = TempDirGuard::new("tree_age");
    let old_dir = guard.0.join("old_temp_dir");
    fs::create_dir_all(&old_dir).unwrap();
    let nested_file = old_dir.join("active.lock");
    fs::write(&nested_file, b"live").unwrap();

    make_dir_old(&old_dir, 72);
    assert!(!is_tree_older_than_hours(&old_dir, 24));

    make_old(&nested_file, 72);
    make_dir_old(&old_dir, 72);
    assert!(is_tree_older_than_hours(&old_dir, 24));
}

#[test]
fn empty_home_env_returns_no_targets() {
    let env = CleanupEnv::for_test("linux", PathBuf::new());
    assert!(!env.has_valid_home());
    assert!(collect_cleanup_targets_with_env(&env, "trash", true).is_empty());
    assert!(collect_cleanup_targets_with_env(&env, "caches", true).is_empty());
    assert!(collect_cleanup_targets_with_env(&env, "dev_caches", true).is_empty());
}

#[test]
fn normalize_filename_handles_all_copy_patterns() {
    assert_eq!(normalize_filename("Report (1).pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report (12).pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report copy.pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report copy 2.pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report_copy.pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report_copy_3.pdf"), "report.pdf");
    assert_eq!(normalize_filename("Report - Copy (2).pdf"), "report.pdf");
    assert_eq!(normalize_filename("copyright.txt"), "copyright.txt");
}

#[test]
fn safe_dev_and_flatpak_caches_are_discovered() {
    let guard = TempDirGuard::new("dev_flatpak_coverage");
    let env = CleanupEnv::for_test("linux", guard.0.clone());

    let maven_artifact = env.maven_repo.join("org/example/lib.jar");
    let nuget_pkg = env.home.join(".nuget/packages/pkg.nupkg");
    let bun_pkg = env.home.join(".bun/install/cache/pkg.tgz");
    let pnpm_pkg = env.cache_dir.join("pnpm/metadata");
    let composer_pkg = env.cache_dir.join("composer/files");
    let flatpak_old = env.home.join(".var/app/org.example.App/cache/old.tmp");

    fs::create_dir_all(maven_artifact.parent().unwrap()).unwrap();
    fs::create_dir_all(nuget_pkg.parent().unwrap()).unwrap();
    fs::create_dir_all(bun_pkg.parent().unwrap()).unwrap();
    fs::create_dir_all(pnpm_pkg.parent().unwrap()).unwrap();
    fs::create_dir_all(composer_pkg.parent().unwrap()).unwrap();
    fs::create_dir_all(flatpak_old.parent().unwrap()).unwrap();

    fs::write(&maven_artifact, b"m").unwrap();
    fs::write(&nuget_pkg, b"n").unwrap();
    fs::write(&bun_pkg, b"b").unwrap();
    fs::write(&pnpm_pkg, b"p").unwrap();
    fs::write(&composer_pkg, b"c").unwrap();
    fs::write(&flatpak_old, b"f").unwrap();
    make_old(&flatpak_old, 48);

    let dev_targets = collect_cleanup_targets_with_env(&env, "dev_caches", true);
    let cache_targets = collect_cleanup_targets_with_env(&env, "caches", true);

    assert!(dev_targets.contains(&env.maven_repo.join("org")));
    assert!(dev_targets.contains(&nuget_pkg));
    assert!(dev_targets.contains(&bun_pkg));
    assert!(dev_targets.contains(&pnpm_pkg));
    assert!(dev_targets.contains(&composer_pkg));
    assert!(cache_targets.contains(&flatpak_old));
}

#[cfg(unix)]
#[test]
fn measure_path_size_uses_physical_size_for_sparse_files() {
    let guard = TempDirGuard::new("sparse_cleanup");
    let sparse = guard.0.join("Docker.raw");
    let f = fs::File::create(&sparse).unwrap();
    f.set_len(200 * 1024 * 1024).unwrap();
    drop(f);

    let measured = measure_path_size(&sparse);
    assert!(
        measured < 1024 * 1024,
        "sparse file should report physical blocks instead of 200 MiB logical len (got {})",
        measured
    );
}

#[test]
fn duplicate_content_hashes_distinguish_different_files_of_same_size() {
    let guard = TempDirGuard::new("dup_hash");
    let a = guard.0.join("alpha.bin");
    let b = guard.0.join("beta.bin");
    let c = guard.0.join("gamma.bin");

    let mut data1 = vec![b'A'; 120_000];
    let mut data2 = vec![b'A'; 120_000];
    data2[60_000] = b'B';

    fs::write(&a, &data1).unwrap();
    fs::write(&b, &data1).unwrap();
    fs::write(&c, &data2).unwrap();
    data1[0] = b'A';

    assert_eq!(partial_file_hash(&a, 120_000), partial_file_hash(&b, 120_000));
    assert_ne!(partial_file_hash(&a, 120_000), partial_file_hash(&c, 120_000));
    assert_eq!(full_file_hash(&a), full_file_hash(&b));
    assert_ne!(full_file_hash(&a), full_file_hash(&c));
}

#[test]
fn scan_dev_bloat_respects_project_markers() {
    let guard = TempDirGuard::new("dev_bloat");
    let rust_proj = guard.0.join("my_rust_app");
    let unrelated_dir = guard.0.join("media_folder");

    fs::create_dir_all(rust_proj.join("target")).unwrap();
    fs::create_dir_all(unrelated_dir.join("target")).unwrap();
    fs::write(rust_proj.join("Cargo.toml"), "[package]\nname=\"x\"\n").unwrap();

    let big_blob = vec![0x7Au8; 1_200_000];
    fs::write(rust_proj.join("target/artifact.bin"), &big_blob).unwrap();
    fs::write(unrelated_dir.join("target/video.bin"), &big_blob).unwrap();

    let items = scan_dev_bloat(Some(&guard.0.to_string_lossy()));
    assert!(items.iter().any(|i| i.project_name == "my_rust_app" && i.kind == "Build & Deps"));
    assert!(!items.iter().any(|i| i.project_name == "media_folder"));
}
