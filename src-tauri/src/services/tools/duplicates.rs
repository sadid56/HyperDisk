use super::{collect_scanned_files, ScannedFileMeta};
use crate::models::DuplicateGroup;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    const FNV_PRIME: u64 = 0x100000001b3;
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub(super) fn partial_file_hash(path: &Path, logical_len: u64) -> Option<u64> {
    let mut file = fs::File::open(path).ok()?;
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut buf = [0u8; 8192];

    let read_head = file.read(&mut buf).ok()?;
    fnv1a_update(&mut hash, &buf[..read_head]);

    if logical_len > 16384 {
        let mid_pos = (logical_len / 2).saturating_sub(4096);
        file.seek(SeekFrom::Start(mid_pos)).ok()?;
        let read_mid = file.read(&mut buf).ok()?;
        fnv1a_update(&mut hash, &buf[..read_mid]);
    }

    if logical_len > 8192 {
        let tail_pos = logical_len.saturating_sub(8192);
        file.seek(SeekFrom::Start(tail_pos)).ok()?;
        let read_tail = file.read(&mut buf).ok()?;
        fnv1a_update(&mut hash, &buf[..read_tail]);
    }

    Some(hash)
}

pub(super) fn full_file_hash(path: &Path) -> Option<u64> {
    let mut file = fs::File::open(path).ok()?;
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        fnv1a_update(&mut hash, &buf[..n]);
    }
    Some(hash)
}

pub fn normalize_filename(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let (stem_raw, ext_suffix) = match lower.rfind('.') {
        Some(dot_idx) if dot_idx > 0 && dot_idx < lower.len() - 1 => {
            (&lower[..dot_idx], &lower[dot_idx..])
        }
        _ => (lower.as_str(), ""),
    };

    let mut stem = stem_raw.trim_end().to_string();
    loop {
        let before_len = stem.len();

        if stem.ends_with(')') {
            if let Some(open_idx) = stem.rfind(" (") {
                let inner = &stem[open_idx + 2..stem.len() - 1];
                if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                    stem.truncate(open_idx);
                    stem = stem.trim_end().to_string();
                }
            }
        }

        for sep in [" - copy ", " copy ", "_copy_"] {
            if let Some(idx) = stem.rfind(sep) {
                let tail = &stem[idx + sep.len()..];
                if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
                    stem.truncate(idx);
                    stem = stem.trim_end().to_string();
                }
            }
        }

        for suffix in [" - copy", " copy", "_copy"] {
            if stem.ends_with(suffix) {
                let new_len = stem.len() - suffix.len();
                stem.truncate(new_len);
                stem = stem.trim_end().to_string();
            }
        }

        if stem.len() == before_len {
            break;
        }
    }

    format!("{}{}", stem, ext_suffix)
}

pub fn get_duplicate_files(app: &tauri::AppHandle) -> Vec<DuplicateGroup> {
    get_duplicate_files_in(app, None)
}

pub fn get_duplicate_files_in(
    app: &tauri::AppHandle,
    target_path: Option<&str>,
) -> Vec<DuplicateGroup> {
    let raw_files = collect_scanned_files(app, target_path);

    let mut by_size: HashMap<u64, Vec<ScannedFileMeta>> = HashMap::new();
    for file in raw_files {
        if file.logical_size >= 100_000 {
            by_size.entry(file.logical_size).or_default().push(file);
        }
    }

    let size_candidates: Vec<ScannedFileMeta> = by_size
        .into_values()
        .filter(|bucket| bucket.len() > 1)
        .flatten()
        .collect();

    let partial_hashed: Vec<(u64, u64, ScannedFileMeta)> = size_candidates
        .into_par_iter()
        .filter_map(|f| {
            let h = partial_file_hash(&f.path, f.logical_size)?;
            Some((f.logical_size, h, f))
        })
        .collect();

    let mut by_partial: HashMap<(u64, u64), Vec<ScannedFileMeta>> = HashMap::new();
    for (len, h, f) in partial_hashed {
        by_partial.entry((len, h)).or_default().push(f);
    }

    let full_candidates: Vec<ScannedFileMeta> = by_partial
        .into_values()
        .filter(|bucket| bucket.len() > 1)
        .flatten()
        .collect();

    let full_hashed: Vec<(u64, u64, ScannedFileMeta)> = full_candidates
        .into_par_iter()
        .filter_map(|f| {
            let h = full_file_hash(&f.path)?;
            Some((f.logical_size, h, f))
        })
        .collect();

    let mut by_full: HashMap<(u64, u64), Vec<ScannedFileMeta>> = HashMap::new();
    for (len, h, f) in full_hashed {
        by_full.entry((len, h)).or_default().push(f);
    }

    let mut dup_groups = Vec::new();
    for (_key, mut files) in by_full {
        if files.len() > 1 {
            files.sort_by(|a, b| {
                a.name
                    .len()
                    .cmp(&b.name.len())
                    .then_with(|| a.path.to_string_lossy().len().cmp(&b.path.to_string_lossy().len()))
            });
            let display_name = normalize_filename(&files[0].name);
            let unit_size = files[0].physical_size;
            let count = files.len() as u32;
            let total_waste = unit_size * (count - 1) as u64;
            let paths = files
                .into_iter()
                .map(|f| f.path.to_string_lossy().to_string())
                .collect();

            dup_groups.push(DuplicateGroup {
                name: display_name,
                size: unit_size,
                count,
                total_waste,
                paths,
            });
        }
    }

    dup_groups.sort_by_key(|group| std::cmp::Reverse(group.total_waste));
    dup_groups.truncate(50);

    dup_groups
}
