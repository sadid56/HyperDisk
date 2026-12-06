use crate::models::{
    FileNode, ProgressPayload, ScanCompletePayload, ScanDeltaPayload,
};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter};

/// Maximum depth cached in RAM during a scan (`0 = root`, `1 = child`, `2 = grandchild`).
/// Deeper trees (`depth > 2`, e.g. `node_modules`, `.git`) are summed with zero string/PathBuf
/// allocation to maximize scan speed and minimize memory usage.
pub const CACHE_MAX_DEPTH: u32 = 2;
const STREAM_EMIT_INTERVAL_MS: u64 = 100;

// ─── Dedicated CPU-Capped Low-Priority Thread Pool ──────────────────────────

static SCANNER_POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();

/// Returns a bounded worker count so background scans never saturate all CPU cores
/// or freeze the main desktop UI.
pub fn scanner_worker_threads() -> usize {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    (cores / 2).clamp(2, 6)
}

fn get_scanner_pool() -> &'static rayon::ThreadPool {
    SCANNER_POOL.get_or_init(|| {
        build_scan_stream_pool().expect("Failed to initialize scanner thread pool")
    })
}

fn build_scan_stream_pool() -> Result<rayon::ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(scanner_worker_threads())
        .thread_name(|idx| format!("hyperdisk-scan-{}", idx))
        .start_handler(|_| crate::platform::set_low_thread_priority())
        .build()
        .map_err(|e| format!("Failed to build scanner thread pool: {}", e))
}

/// Runs a closure inside the dedicated CPU-capped, low-priority scanner pool.
pub fn run_in_scanner_pool<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    get_scanner_pool().install(f)
}

// ─── Sharded Hardlink Deduplication ─────────────────────────────────────────

const INODE_SHARDS: usize = 64;

pub struct SeenInodes {
    skipped: AtomicUsize,
    shards: [Mutex<HashSet<(u64, u64)>>; INODE_SHARDS],
}

impl Default for SeenInodes {
    fn default() -> Self {
        Self::new()
    }
}

impl SeenInodes {
    pub fn new() -> Self {
        Self {
            skipped: AtomicUsize::new(0),
            shards: std::array::from_fn(|_| Mutex::new(HashSet::new())),
        }
    }

    pub(crate) fn record_skipped(&self) {
        self.skipped.fetch_add(1, Ordering::Relaxed);
    }

    /// Inserts `(dev, ino)` and returns `true` if it has not been counted yet.
    pub fn check_and_insert(&self, dev: u64, ino: u64) -> bool {
        let idx = ((dev ^ ino) as usize) & (INODE_SHARDS - 1);
        let mut guard = self.shards[idx].lock().unwrap_or_else(|e| e.into_inner());
        guard.insert((dev, ino))
    }
}

// ─── Physical Size Helpers ──────────────────────────────────────────────────

/// Computes exact physical bytes occupied on disk (handles sparse files, APFS compression,
/// and cloud/dataless placeholders).
pub fn compute_physical_size(alloc_size: u64, logical_size: u64, is_dataless: bool) -> u64 {
    if is_dataless {
        return 0;
    }
    if alloc_size > 0 {
        std::cmp::min(logical_size, alloc_size)
    } else if logical_size <= 4096 {
        logical_size
    } else {
        0
    }
}

pub fn file_physical_size(path: &Path, meta: &fs::Metadata) -> u64 {
    crate::platform::file_physical_size(path, meta)
}

// ─── Shallow In-Memory Directory Cache (Depth 0..=CACHE_MAX_DEPTH) ──────────

#[derive(Clone, Debug)]
struct CachedEntry {
    name: String,
    size: u64,
    is_directory: bool,
    is_symlink: bool,
}

#[derive(Clone, Debug)]
struct CachedDir {
    children: Vec<CachedEntry>,
}

struct CachedTree {
    dirs: HashMap<PathBuf, CachedDir>,
}

#[derive(Default)]
pub struct ScanCache {
    active: Mutex<Option<Arc<ScanSession>>>,
}

impl ScanCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn begin_scan(&self, id: Option<String>) -> Arc<ScanSession> {
        let session = Arc::new(ScanSession {
            id,
            ..ScanSession::default()
        });
        let previous = self
            .active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Arc::clone(&session));
        if let Some(previous) = previous {
            previous.cancel();
        }
        session
    }

    fn active_session(&self) -> Option<Arc<ScanSession>> {
        self.active.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn session(&self, id: &str) -> Option<Arc<ScanSession>> {
        self.active_session()
            .filter(|session| session.id.as_deref() == Some(id))
    }

    pub(crate) fn pause_active_scan(&self, id: &str) {
        if let Some(session) = self.session(id) {
            session.pause();
        }
    }

    pub(crate) fn resume_active_scan(&self, id: &str) {
        if let Some(session) = self.session(id) {
            session.resume();
        }
    }

    pub(crate) fn cancel_active_scan(&self, id: &str) {
        if let Some(session) = self.session(id) {
            session.cancel();
        }
    }

    pub fn invalidate_tree(&self) {
        if let Some(session) = self.active_session() {
            session.invalidate_tree();
        }
    }

    pub fn clear(&self) {
        if let Some(prev) = self
            .active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            prev.cancel();
        }
    }

    pub fn get_path(&self, id: usize) -> Option<String> {
        self.active_session()?.get_path(id)
    }
}

#[derive(Default)]
pub(crate) struct ScanSession {
    id: Option<String>,
    cancelled: AtomicBool,
    paused: AtomicBool,
    pause_lock: Mutex<()>,
    pause_cv: Condvar,
    nodes: Mutex<Vec<FileNode>>,
    tree: Mutex<Option<CachedTree>>,
}

impl ScanSession {
    pub(crate) fn pause(&self) {
        self.paused.store(true, Ordering::Release);
    }

    pub(crate) fn resume(&self) {
        let _guard = self.pause_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.paused.store(false, Ordering::Release);
        self.pause_cv.notify_all();
    }

    pub(crate) fn cancel(&self) {
        let _guard = self.pause_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.cancelled.store(true, Ordering::Release);
        self.paused.store(false, Ordering::Release);
        self.pause_cv.notify_all();
    }

    #[inline]
    pub(crate) fn wait_if_paused(&self) -> bool {
        if self.cancelled.load(Ordering::Relaxed) {
            return true;
        }
        if !self.paused.load(Ordering::Acquire) {
            return false;
        }
        let mut guard = self.pause_lock.lock().unwrap_or_else(|e| e.into_inner());
        while self.paused.load(Ordering::Acquire) && !self.cancelled.load(Ordering::Acquire) {
            guard = self.pause_cv.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn invalidate_tree(&self) {
        let mut guard = self.tree.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }

    fn store_tree(&self, mut dirs: HashMap<PathBuf, CachedDir>) {
        let mut guard = self.tree.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tree) = guard.take() {
            for (path, dir) in tree.dirs {
                dirs.entry(path).or_insert(dir);
            }
        }
        *guard = Some(CachedTree { dirs });
    }

    fn merge_subtree(&self, new_dirs: HashMap<PathBuf, CachedDir>) {
        let mut guard = self.tree.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut tree) = *guard {
            tree.dirs.extend(new_dirs);
        } else {
            *guard = Some(CachedTree { dirs: new_dirs });
        }
    }

    fn cached_entries(&self, dir_path: &Path) -> Option<Vec<CachedEntry>> {
        let guard = self.tree.lock().unwrap_or_else(|e| e.into_inner());
        let tree = guard.as_ref()?;
        tree.dirs.get(dir_path).map(|dir| dir.children.clone())
    }

    pub(crate) fn load_cached_children(
        &self,
        dir_path: &Path,
        parent_id: usize,
    ) -> Result<Option<Vec<FileNode>>, String> {
        let entries = self.cached_entries(dir_path).or_else(|| {
            fs::canonicalize(dir_path)
                .ok()
                .and_then(|path| self.cached_entries(&path))
        });

        entries
            .map(|entries| self.append_children(parent_id, entries))
            .transpose()
    }

    #[cfg(test)]
    fn has_cached_dir(&self, dir_path: &Path) -> bool {
        let guard = self.tree.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .is_some_and(|t| t.dirs.contains_key(dir_path))
    }

    pub fn get_path(&self, id: usize) -> Option<String> {
        let nodes = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        if id >= nodes.len() {
            return None;
        }

        let mut path_parts = Vec::new();
        let mut curr_id = id;
        let mut visited = HashSet::new();

        loop {
            if !visited.insert(curr_id) {
                break;
            }
            let node = &nodes[curr_id];

            if node.parent_id.is_none() {
                if !node.path.is_empty() {
                    path_parts.push(node.path.clone());
                } else {
                    path_parts.push(node.name.clone());
                }
                break;
            } else {
                path_parts.push(node.name.clone());
                curr_id = node.parent_id?;
            }
        }

        path_parts.reverse();
        Some(crate::platform::format_joined_path(path_parts))
    }

    fn store_nodes(&self, nodes: Vec<FileNode>) {
        let mut cache = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        *cache = nodes;
    }

    fn update_stream_root_nodes(&self, final_root_nodes: &[FileNode]) {
        let mut cache = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() < final_root_nodes.len() {
            *cache = final_root_nodes.to_vec();
            return;
        }
        for node in final_root_nodes {
            if node.id == 0 {
                cache[0] = node.clone();
            } else if node.id < cache.len() {
                let existing_children = std::mem::take(&mut cache[node.id].child_ids);
                cache[node.id] = node.clone();
                if !existing_children.is_empty() {
                    cache[node.id].child_ids = existing_children;
                }
            }
        }
    }

    fn append_children(
        &self,
        parent_id: usize,
        entries: Vec<CachedEntry>,
    ) -> Result<Vec<FileNode>, String> {
        let mut nodes = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        let parent = nodes
            .get(parent_id)
            .ok_or_else(|| "Folder is missing from the scan".to_string())?;
        if !parent.child_ids.is_empty() {
            return Ok(parent.child_ids.iter().map(|&id| nodes[id].clone()).collect());
        }

        // Allocate IDs and link children under the same lock.
        let start_id = nodes.len();
        let children: Vec<FileNode> = (start_id..)
            .zip(entries)
            .map(|(id, entry)| FileNode {
                id,
                name: entry.name,
                path: String::new(),
                is_directory: entry.is_directory,
                is_symlink: entry.is_symlink,
                size: entry.size,
                child_ids: Vec::new(),
                parent_id: Some(parent_id),
                created_at: None,
            })
            .collect();
        nodes[parent_id].child_ids = (start_id..start_id + children.len()).collect();
        nodes.extend_from_slice(&children);
        Ok(children)
    }
}

// ─── Low-Level Cross-Platform Directory Readers ──────────────────────────────

pub struct RawDirEntries {
    pub subdirs: Vec<(String, PathBuf, bool)>,
    pub files: Vec<(String, u64, bool, bool)>,
}

fn read_dir_fallback(
    dir_path: &Path,
    seen: &SeenInodes,
    root_dev: Option<u64>,
) -> RawDirEntries {
    let mut result = RawDirEntries {
        subdirs: Vec::new(),
        files: Vec::new(),
    };

    let Ok(read_dir) = fs::read_dir(dir_path) else {
        seen.record_skipped();
        return result;
    };

    for item in read_dir {
        let Ok(entry) = item else {
            seen.record_skipped();
            continue;
        };
        let Ok(ft) = entry.file_type() else {
            seen.record_skipped();
            continue;
        };

        let name = entry.file_name().to_string_lossy().into_owned();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }

        if ft.is_symlink() {
            let entry_path = entry.path();
            let points_to_dir = fs::metadata(&entry_path).map(|m| m.is_dir()).unwrap_or(false);
            result.files.push((name, 0, true, points_to_dir));
            continue;
        }

        if ft.is_dir() {
            if crate::platform::should_skip_child_dir(dir_path, &name) {
                continue;
            }
            let child_path = entry.path();
            if let Ok(meta) = entry.metadata() {
                if crate::platform::should_skip_special_entry(&meta) {
                    result.files.push((name, 0, true, meta.is_dir()));
                    continue;
                }
            }
            if !crate::platform::is_same_device(&child_path, root_dev) {
                continue;
            }
            result.subdirs.push((name, child_path, false));
        } else if ft.is_file() {
            let Ok(meta) = entry.metadata() else {
                seen.record_skipped();
                continue;
            };
            if crate::platform::should_skip_special_entry(&meta) {
                result.files.push((name, 0, true, false));
                continue;
            }
            let path = entry.path();
            let mut size = file_physical_size(&path, &meta);
            if size > 0 {
                if let Some((dev, ino)) = crate::platform::try_hardlink_id(&path, &meta) {
                    if !seen.check_and_insert(dev, ino) {
                        size = 0;
                    }
                }
            }
            result.files.push((name, size, false, false));
        }
    }

    result
}

fn read_dir_size_only_fallback(
    dir_path: &Path,
    seen: &SeenInodes,
    root_dev: Option<u64>,
) -> (u64, Vec<PathBuf>, usize) {
    let mut direct_bytes: u64 = 0;
    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut item_count: usize = 0;

    let Ok(read_dir) = fs::read_dir(dir_path) else {
        seen.record_skipped();
        return (0, subdirs, 0);
    };

    for item in read_dir {
        let Ok(entry) = item else {
            seen.record_skipped();
            continue;
        };
        let Ok(ft) = entry.file_type() else {
            seen.record_skipped();
            continue;
        };
        item_count += 1;

        if ft.is_symlink() {
            continue;
        }

        if ft.is_dir() {
            let os_name = entry.file_name();
            let name = os_name.to_string_lossy();
            if crate::platform::should_skip_child_dir(dir_path, &name) {
                continue;
            }
            let child_path = entry.path();
            if let Ok(meta) = entry.metadata() {
                if crate::platform::should_skip_special_entry(&meta) {
                    continue;
                }
            }
            if !crate::platform::is_same_device(&child_path, root_dev) {
                continue;
            }
            subdirs.push(child_path);
        } else if ft.is_file() {
            let Ok(meta) = entry.metadata() else {
                seen.record_skipped();
                continue;
            };
            if crate::platform::should_skip_special_entry(&meta) {
                continue;
            }
            let path = entry.path();
            let mut size = file_physical_size(&path, &meta);
            if size > 0 {
                if let Some((dev, ino)) = crate::platform::try_hardlink_id(&path, &meta) {
                    if !seen.check_and_insert(dev, ino) {
                        size = 0;
                    }
                }
            }
            direct_bytes = direct_bytes.saturating_add(size);
        }
    }

    (direct_bytes, subdirs, item_count)
}

fn read_directory_entries_fast(
    dir_path: &Path,
    seen: &SeenInodes,
    root_dev: Option<u64>,
) -> RawDirEntries {
    crate::platform::try_read_dir_bulk(dir_path, seen)
        .unwrap_or_else(|| read_dir_fallback(dir_path, seen, root_dev))
}

fn read_directory_size_only_fast(
    dir_path: &Path,
    seen: &SeenInodes,
    root_dev: Option<u64>,
) -> (u64, Vec<PathBuf>, usize) {
    crate::platform::try_read_dir_size_only_bulk(dir_path, seen)
        .unwrap_or_else(|| read_dir_size_only_fallback(dir_path, seen, root_dev))
}

// ─── Live Stream Emitter ────────────────────────────────────────────────────

struct LiveStreamContext<'a> {
    app: &'a AppHandle,
    scan_id: &'a str,
    root_node: &'a FileNode,
    live_sizes: &'a [AtomicU64],
    child_meta: &'a [(usize, String, bool, bool)], // (node_id, name, is_directory, is_symlink)
    root_live_size: &'a AtomicU64,
    item_count: &'a AtomicUsize,
    last_emit_ms: &'a AtomicU64,
    start: Instant,
}

impl<'a> LiveStreamContext<'a> {
    fn record_and_maybe_emit(&self, top_child_id: usize, bytes: u64, items: usize, current_path: &Path) {
        if bytes > 0 {
            if top_child_id < self.live_sizes.len() {
                self.live_sizes[top_child_id].fetch_add(bytes, Ordering::Relaxed);
            }
            self.root_live_size.fetch_add(bytes, Ordering::Relaxed);
        }
        let total_items = self.item_count.fetch_add(items, Ordering::Relaxed) + items;

        let now_ms = self.start.elapsed().as_millis() as u64;
        let prev_ms = self.last_emit_ms.load(Ordering::Relaxed);
        if now_ms.saturating_sub(prev_ms) >= STREAM_EMIT_INTERVAL_MS
            && self
                .last_emit_ms
                .compare_exchange(prev_ms, now_ms, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            self.emit_snapshot(total_items, current_path);
        }
    }

    fn emit_snapshot(&self, total_items: usize, current_path: &Path) {
        let root_size = self.root_live_size.load(Ordering::Relaxed);

        let mut updated: Vec<FileNode> = Vec::with_capacity(self.child_meta.len() + 1);
        let mut child_order: Vec<(usize, bool, u64)> = Vec::with_capacity(self.child_meta.len());

        for &(node_id, ref name, is_directory, is_symlink) in self.child_meta {
            let sz = self.live_sizes[node_id].load(Ordering::Relaxed);
            child_order.push((node_id, is_directory, sz));
            if !is_directory || is_symlink { continue; }
            updated.push(FileNode {
                id: node_id,
                name: name.clone(),
                path: String::new(),
                is_directory,
                is_symlink,
                size: sz,
                child_ids: Vec::new(),
                parent_id: Some(0),
                created_at: None,
            });
        }

        child_order.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        let mut root_updated = self.root_node.clone();
        root_updated.size = root_size;
        root_updated.child_ids = child_order.into_iter().map(|(id, _, _)| id).collect();
        updated.push(root_updated);

        let _ = self.app.emit(
            "scan-delta",
            ScanDeltaPayload {
                scan_id: self.scan_id.to_string(),
                added: Vec::new(),
                updated,
                path: self.root_node.path.clone(),
                count: total_items,
                done: false,
            },
        );

        let _ = self.app.emit(
            "scan-progress",
            ProgressPayload {
                scan_id: Some(self.scan_id.to_string()),
                path: current_path.to_string_lossy().into_owned(),
                count: total_items,
            },
        );
    }
}

// ─── Zero-Allocation & Hybrid Parallel Walkers ──────────────────────────────

fn sum_dir_zero_alloc(
    dir_path: &Path,
    seen: &SeenInodes,
    root_dev: Option<u64>,
    session: Option<&ScanSession>,
    stream_ctx: Option<(&LiveStreamContext<'_>, usize)>,
) -> u64 {
    if session.is_some_and(ScanSession::wait_if_paused) {
        return 0;
    }

    let (direct_bytes, subdirs, item_count) = read_directory_size_only_fast(dir_path, seen, root_dev);

    if let Some((ctx, child_id)) = stream_ctx {
        ctx.record_and_maybe_emit(child_id, direct_bytes, item_count, dir_path);
    }

    let sub_sum: u64 = if subdirs.len() > 1 {
        subdirs
            .into_par_iter()
            .map(|sub| sum_dir_zero_alloc(&sub, seen, root_dev, session, stream_ctx))
            .sum()
    } else {
        subdirs
            .into_iter()
            .map(|sub| sum_dir_zero_alloc(&sub, seen, root_dev, session, stream_ctx))
            .sum()
    };

    direct_bytes.saturating_add(sub_sum)
}

fn walk_tree_cached(
    dir_path: &Path,
    depth: u32,
    seen: &SeenInodes,
    root_dev: Option<u64>,
    session: Option<&ScanSession>,
    cache_map: &Mutex<HashMap<PathBuf, CachedDir>>,
    stream_ctx: Option<(&LiveStreamContext<'_>, usize)>,
) -> u64 {
    if session.is_some_and(ScanSession::wait_if_paused) {
        return 0;
    }

    let entries = read_directory_entries_fast(dir_path, seen, root_dev);
    let item_count = entries.subdirs.len() + entries.files.len();
    let direct_bytes: u64 = entries
        .files
        .iter()
        .fold(0u64, |acc, f| acc.saturating_add(f.1));

    if let Some((ctx, child_id)) = stream_ctx {
        ctx.record_and_maybe_emit(child_id, direct_bytes, item_count, dir_path);
    }

    let next_depth = depth + 1;
    let sub_results: Vec<(String, bool, u64)> = if entries.subdirs.len() > 1 {
        entries
            .subdirs
            .into_par_iter()
            .map(|(name, sub_path, is_sym)| {
                if is_sym {
                    (name, true, 0)
                } else if next_depth > CACHE_MAX_DEPTH {
                    let sz = sum_dir_zero_alloc(&sub_path, seen, root_dev, session, stream_ctx);
                    (name, false, sz)
                } else {
                    let sz = walk_tree_cached(
                        &sub_path,
                        next_depth,
                        seen,
                        root_dev,
                        session,
                        cache_map,
                        stream_ctx,
                    );
                    (name, false, sz)
                }
            })
            .collect()
    } else {
        entries
            .subdirs
            .into_iter()
            .map(|(name, sub_path, is_sym)| {
                if is_sym {
                    (name, true, 0)
                } else if next_depth > CACHE_MAX_DEPTH {
                    let sz = sum_dir_zero_alloc(&sub_path, seen, root_dev, session, stream_ctx);
                    (name, false, sz)
                } else {
                    let sz = walk_tree_cached(
                        &sub_path,
                        next_depth,
                        seen,
                        root_dev,
                        session,
                        cache_map,
                        stream_ctx,
                    );
                    (name, false, sz)
                }
            })
            .collect()
    };

    let mut total_size = direct_bytes;
    let mut children = Vec::with_capacity(sub_results.len() + entries.files.len());

    for (name, is_sym, sz) in sub_results {
        total_size = total_size.saturating_add(sz);
        children.push(CachedEntry {
            name,
            size: sz,
            is_directory: true,
            is_symlink: is_sym,
        });
    }

    for (name, size, is_sym, points_to_dir) in entries.files {
        children.push(CachedEntry {
            name,
            size,
            is_directory: is_sym && points_to_dir,
            is_symlink: is_sym,
        });
    }

    children.sort_unstable_by(|a, b| {
        b.is_directory
            .cmp(&a.is_directory)
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| a.name.cmp(&b.name))
    });

    cache_map
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(dir_path.to_path_buf(), CachedDir { children });

    total_size
}

/// Fast zero-allocation physical directory size calculation on the CPU-capped low-priority pool.
pub fn fast_dir_size(path: &Path) -> u64 {
    if !path.is_dir() {
        return 0;
    }

    if crate::platform::is_dir_size_parallel_excluded(&path.to_string_lossy()) {
        return 0;
    }

    let root_dev = crate::platform::dir_device_id(path);

    let seen = SeenInodes::new();
    run_in_scanner_pool(|| sum_dir_zero_alloc(path, &seen, root_dev, None, None))
}

// ─── Scanner Service ────────────────────────────────────────────────────────

pub struct Scanner;

impl Default for Scanner {
    fn default() -> Self {
        Self::new()
    }
}

impl Scanner {
    pub fn new() -> Self {
        Self
    }

    pub(crate) fn scan(
        &mut self,
        target_path: &str,
        app: Option<&AppHandle>,
        session: &ScanSession,
    ) -> Result<Vec<FileNode>, String> {
        let root_path = Path::new(target_path);
        if !root_path.exists() {
            return Err(format!("Target path does not exist: {}", target_path));
        }

        let root_created_at = fs::metadata(root_path).ok().and_then(|m| {
            m.created()
                .or_else(|_| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
        });

        let root_name = root_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| target_path.to_string());

        let root_dev = crate::platform::dir_device_id(root_path);

        let seen = SeenInodes::new();
        let cache_map: Mutex<HashMap<PathBuf, CachedDir>> = Mutex::new(HashMap::new());

        let root_size = run_in_scanner_pool(|| {
            walk_tree_cached(
                root_path, 0, &seen, root_dev, Some(session), &cache_map, None,
            )
        });

        if session.cancelled.load(Ordering::Relaxed) {
            return Err("Scan cancelled".to_string());
        }

        let dirs_map = cache_map.into_inner().unwrap();
        let root_children = dirs_map
            .get(root_path)
            .map(|d| d.children.clone())
            .unwrap_or_default();

        session.store_tree(dirs_map);

        let mut nodes = Vec::with_capacity(root_children.len() + 1);
        nodes.push(FileNode {
            id: 0,
            name: root_name,
            path: target_path.to_string(),
            is_directory: true,
            is_symlink: false,
            size: root_size,
            child_ids: Vec::with_capacity(root_children.len()),
            parent_id: None,
            created_at: root_created_at,
        });

        let mut child_ids = Vec::with_capacity(root_children.len());
        for entry in root_children {
            let child_id = nodes.len();
            child_ids.push(child_id);
            nodes.push(FileNode {
                id: child_id,
                name: entry.name,
                path: String::new(),
                is_directory: entry.is_directory,
                is_symlink: entry.is_symlink,
                size: entry.size,
                child_ids: Vec::new(),
                parent_id: Some(0),
                created_at: None,
            });
        }
        nodes[0].child_ids = child_ids;

        if let Some(handle) = app {
            if let Some(sid) = &session.id {
                let _ = handle.emit(
                    "scan-progress",
                    ProgressPayload {
                        scan_id: Some(sid.to_string()),
                        path: target_path.to_string(),
                        count: nodes.len(),
                    },
                );
            }
        }

        session.store_nodes(nodes.clone());
        Ok(nodes)
    }

    /// Streams root + direct children within milliseconds, then updates sizes live every ~100ms
    /// (KDE Filelight style) while populating the shallow depth `0..=2` cache in RAM.
    pub(crate) fn scan_stream(
        &mut self,
        target_path: &str,
        app: &AppHandle,
        session: &ScanSession,
        scan_id: String,
    ) -> Result<(), String> {
        let cancel = &session.cancelled;
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }

        let root_path = Path::new(target_path);
        if !root_path.exists() {
            return Err(format!("Target path does not exist: {}", target_path));
        }

        let root_created_at = fs::metadata(root_path).ok().and_then(|m| {
            m.created()
                .or_else(|_| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
        });

        let root_name = root_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| target_path.to_string());

        let root_dev = crate::platform::dir_device_id(root_path);

        let seen = SeenInodes::new();
        let top_entries = read_directory_entries_fast(root_path, &seen, root_dev);
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }

        let mut initial_files = top_entries.files;
        initial_files.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let direct_files_sum: u64 = initial_files
            .iter()
            .fold(0u64, |acc, f| acc.saturating_add(f.1));

        let total_top = top_entries.subdirs.len() + initial_files.len();
        let mut initial_nodes = Vec::with_capacity(total_top + 1);
        let mut root_node = FileNode {
            id: 0,
            name: root_name,
            path: target_path.to_string(),
            is_directory: true,
            is_symlink: false,
            size: direct_files_sum,
            child_ids: (1..=total_top).collect(),
            parent_id: None,
            created_at: root_created_at,
        };
        initial_nodes.push(root_node.clone());

        let mut child_meta: Vec<(usize, String, bool, bool)> = Vec::with_capacity(total_top);
        let mut dir_tasks: Vec<(usize, String, PathBuf, bool)> =
            Vec::with_capacity(top_entries.subdirs.len());

        for (name, sub_path, is_sym) in top_entries.subdirs {
            let id = initial_nodes.len();
            initial_nodes.push(FileNode {
                id,
                name: name.clone(),
                path: String::new(),
                is_directory: true,
                is_symlink: is_sym,
                size: 0,
                child_ids: Vec::new(),
                parent_id: Some(0),
                created_at: None,
            });
            child_meta.push((id, name.clone(), true, is_sym));
            dir_tasks.push((id, name, sub_path, is_sym));
        }

        for (name, size, is_sym, points_to_dir) in initial_files {
            let id = initial_nodes.len();
            let is_dir = is_sym && points_to_dir;
            initial_nodes.push(FileNode {
                id,
                name: name.clone(),
                path: String::new(),
                is_directory: is_dir,
                is_symlink: is_sym,
                size,
                child_ids: Vec::new(),
                parent_id: Some(0),
                created_at: None,
            });
            child_meta.push((id, name, is_dir, is_sym));
        }

        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        session.store_nodes(initial_nodes.clone());

        // Deliver the root before walking its subdirectories.
        for chunk in initial_nodes.chunks(50000) {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let _ = app.emit(
                "scan-delta",
                ScanDeltaPayload {
                    scan_id: scan_id.clone(),
                    added: chunk.to_vec(),
                    updated: Vec::new(),
                    path: target_path.to_string(),
                    count: initial_nodes.len(),
                    done: false,
                },
            );
        }

        let live_sizes: Vec<AtomicU64> = initial_nodes
            .iter()
            .map(|n| AtomicU64::new(n.size))
            .collect();
        let root_live_size = AtomicU64::new(direct_files_sum);
        let item_count = AtomicUsize::new(initial_nodes.len());
        let last_emit_ms = AtomicU64::new(0);
        let start = Instant::now();

        let stream_ctx = LiveStreamContext {
            app,
            scan_id: &scan_id,
            root_node: &root_node,
            live_sizes: &live_sizes,
            child_meta: &child_meta,
            root_live_size: &root_live_size,
            item_count: &item_count,
            last_emit_ms: &last_emit_ms,
            start,
        };

        let cache_map: Mutex<HashMap<PathBuf, CachedDir>> = Mutex::new(HashMap::new());
        let scan_pool = build_scan_stream_pool()?;
        let dir_final_sizes: Vec<(usize, String, bool, u64)> = scan_pool.install(|| {
            if dir_tasks.len() > 1 {
                dir_tasks
                    .into_par_iter()
                    .map(|(id, name, sub_path, is_sym)| {
                        let sz = if is_sym {
                            0
                        } else {
                            walk_tree_cached(
                                &sub_path,
                                1,
                                &seen,
                                root_dev,
                                Some(session),
                                &cache_map,
                                Some((&stream_ctx, id)),
                            )
                        };
                        live_sizes[id].store(sz, Ordering::Relaxed);
                        (id, name, is_sym, sz)
                    })
                    .collect()
            } else {
                dir_tasks
                    .into_iter()
                    .map(|(id, name, sub_path, is_sym)| {
                        let sz = if is_sym {
                            0
                        } else {
                            walk_tree_cached(
                                &sub_path,
                                1,
                                &seen,
                                root_dev,
                                Some(session),
                                &cache_map,
                                Some((&stream_ctx, id)),
                            )
                        };
                        live_sizes[id].store(sz, Ordering::Relaxed);
                        (id, name, is_sym, sz)
                    })
                    .collect()
            }
        });

        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }

        let total_dir_size: u64 = dir_final_sizes
            .iter()
            .fold(0u64, |acc, d| acc.saturating_add(d.3));
        let root_final_size = direct_files_sum.saturating_add(total_dir_size);
        let final_total_items = item_count.load(Ordering::Relaxed);

        let mut final_updated: Vec<FileNode> = Vec::with_capacity(initial_nodes.len());
        let mut sorted_child_order: Vec<(usize, bool, u64, &str)> =
            Vec::with_capacity(child_meta.len());

        for (id, name, is_sym, sz) in dir_final_sizes {
            final_updated.push(FileNode {
                id,
                name,
                path: String::new(),
                is_directory: true,
                is_symlink: is_sym,
                size: sz,
                child_ids: Vec::new(),
                parent_id: Some(0),
                created_at: None,
            });
        }
        // Append file nodes cleanly from initial_nodes slice (indices after subdirs)
        for node in &initial_nodes[1..] {
            if !node.is_directory || node.is_symlink {
                final_updated.push(node.clone());
            }
        }
        for node in &final_updated {
            sorted_child_order.push((node.id, node.is_directory, node.size, &node.name));
        }
        sorted_child_order.sort_unstable_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.3.cmp(b.3))
        });

        let cached_root_children: Vec<CachedEntry> = sorted_child_order
            .iter()
            .map(|&(id, is_dir, sz, name)| CachedEntry {
                name: name.to_string(),
                size: sz,
                is_directory: is_dir,
                is_symlink: initial_nodes[id].is_symlink,
            })
            .collect();

        let mut dirs_map = cache_map.into_inner().unwrap();
        dirs_map.insert(
            root_path.to_path_buf(),
            CachedDir {
                children: cached_root_children,
            },
        );
        session.store_tree(dirs_map);

        root_node.size = root_final_size;
        root_node.child_ids = sorted_child_order.iter().map(|&(id, _, _, _)| id).collect();

        // Build full dense Vec ordered by id for ScanCache update
        let mut dense_nodes = initial_nodes;
        dense_nodes[0] = root_node.clone();
        for node in &final_updated {
            dense_nodes[node.id] = node.clone();
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        session.update_stream_root_nodes(&dense_nodes);

        final_updated.push(root_node);

        let _ = app.emit(
            "scan-delta",
            ScanDeltaPayload {
                scan_id: scan_id.clone(),
                added: Vec::new(),
                updated: final_updated,
                path: target_path.to_string(),
                count: final_total_items,
                done: true,
            },
        );

        let _ = app.emit(
            "scan-complete",
            ScanCompletePayload {
                scan_id,
                count: final_total_items,
                total_nodes: dense_nodes.len(),
                skipped: seen.skipped.load(Ordering::Relaxed),
            },
        );

        Ok(())
    }

    /// Scans a directory subtree on cache miss using depth `0..=CACHE_MAX_DEPTH` caching
    /// and zero-alloc deep summing, populating this scan's cache.
    pub(crate) fn scan_subtree_into_cache(
        &mut self,
        target_path: &str,
        parent_id: usize,
        session: &ScanSession,
    ) -> Result<Vec<FileNode>, String> {
        let root_path = Path::new(target_path);
        if !root_path.exists() {
            return Err(format!("Target path does not exist: {}", target_path));
        }

        let root_dev = crate::platform::dir_device_id(root_path);

        let seen = SeenInodes::new();
        let cache_map: Mutex<HashMap<PathBuf, CachedDir>> = Mutex::new(HashMap::new());
        run_in_scanner_pool(|| {
            walk_tree_cached(root_path, 0, &seen, root_dev, None, &cache_map, None);
        });

        if seen.skipped.load(Ordering::Relaxed) > 0 {
            fs::read_dir(root_path).map_err(|error| format!("Cannot read {}: {}", target_path, error))?;
        }
        let dirs_map = cache_map.into_inner().unwrap();
        let entries = dirs_map
            .get(root_path)
            .map(|d| d.children.clone())
            .unwrap_or_default();

        session.merge_subtree(dirs_map);
        session.append_children(parent_id, entries)
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "hyperdisk_scanner_test_{}_{}_{}",
            label,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn worker_thread_count_is_bounded() {
        let count = scanner_worker_threads();
        assert!((2..=6).contains(&count), "expected 2..=6, got {}", count);
    }

    #[test]
    fn hardlinks_are_deduplicated_and_symlink_loops_are_safe() {
        let dir = make_temp_dir("hardlink_symlink");
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();

        let file_a = dir.join("original.bin");
        {
            let mut f = fs::File::create(&file_a).unwrap();
            f.write_all(&vec![0xAB; 64 * 1024]).unwrap();
        }
        let expected_single = {
            let meta = fs::metadata(&file_a).unwrap();
            file_physical_size(&file_a, &meta)
        };

        let hardlink_b = sub.join("hardlink.bin");
        fs::hard_link(&file_a, &hardlink_b).unwrap();

        #[cfg(unix)]
        std::os::unix::fs::symlink(&dir, sub.join("loop_to_parent")).unwrap();

        let measured = fast_dir_size(&dir);
        assert_eq!(
            measured, expected_single,
            "hardlinked file should only be counted once (got {}, expected {})",
            measured, expected_single
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_cache_serves_instant_sorted_children() {
        let dir = make_temp_dir("cache_children");
        let nested = dir.join("nested");
        fs::create_dir_all(&nested).unwrap();

        let small_file = nested.join("small.txt");
        let big_file = nested.join("big.bin");
        fs::write(&small_file, b"hello").unwrap();
        fs::write(&big_file, vec![1u8; 32 * 1024]).unwrap();

        let session = ScanSession::default();
        let mut scanner = Scanner::new();
        let root_nodes = scanner
            .scan(&dir.to_string_lossy(), None, &session)
            .unwrap();

        assert!(root_nodes.len() >= 2);
        let nested_node = root_nodes.iter().find(|n| n.name == "nested").unwrap();
        assert!(nested_node.is_directory);

        let cached_children = session
            .load_cached_children(&nested, nested_node.id)
            .unwrap()
            .expect("nested folder must be cached after initial root scan");

        assert_eq!(cached_children.len(), 2);
        assert_eq!(cached_children[0].name, "big.bin");
        assert_eq!(cached_children[1].name, "small.txt");
        assert!(cached_children[0].size > cached_children[1].size);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_alloc_deep_sum_matches_exact_sizes_and_limits_cache_depth() {
        let dir = make_temp_dir("hybrid_depth");
        let l1 = dir.join("l1");
        let l2 = l1.join("l2");
        let l3 = l2.join("l3");
        let l4 = l3.join("l4");
        let l5 = l4.join("l5");
        fs::create_dir_all(&l5).unwrap();

        let files = [
            (l1.join("f1.bin"), vec![1u8; 8 * 1024]),
            (l3.join("f3.bin"), vec![2u8; 16 * 1024]),
            (l5.join("f5.bin"), vec![3u8; 32 * 1024]),
        ];
        let mut expected_total = 0u64;
        for (p, data) in &files {
            fs::write(p, data).unwrap();
            expected_total += file_physical_size(p, &fs::metadata(p).unwrap());
        }

        let session = ScanSession::default();
        let mut scanner = Scanner::new();
        let root_nodes = scanner
            .scan(&dir.to_string_lossy(), None, &session)
            .unwrap();

        assert_eq!(root_nodes[0].size, expected_total);
        // Depths 0..=2 are cached
        assert!(session.has_cached_dir(&dir));
        assert!(session.has_cached_dir(&l1));
        assert!(session.has_cached_dir(&l2));
        // Depths > CACHE_MAX_DEPTH are summed zero-alloc and not held in RAM
        assert!(!session.has_cached_dir(&l3));
        assert!(!session.has_cached_dir(&l4));

        // Drilling into depth 3 hits scan_subtree_into_cache accurately
        let l1_children = session.load_cached_children(&l1, 1).unwrap().unwrap();
        let l2_id = l1_children.iter().find(|n| n.name == "l2").unwrap().id;
        let l2_children = session.load_cached_children(&l2, l2_id).unwrap().unwrap();
        let l3_id = l2_children.iter().find(|n| n.name == "l3").unwrap().id;
        let subtree_nodes = scanner
            .scan_subtree_into_cache(&l3.to_string_lossy(), l3_id, &session)
            .unwrap();
        assert_eq!(subtree_nodes.len(), 2);
        assert!(session.has_cached_dir(&l3));
        assert!(session.has_cached_dir(&l4));

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn sparse_file_reports_physical_size_not_logical() {
        let dir = make_temp_dir("sparse");
        let sparse_path = dir.join("sparse.img");
        let f = fs::File::create(&sparse_path).unwrap();
        f.set_len(10 * 1024 * 1024).unwrap();
        drop(f);

        let total = fast_dir_size(&dir);
        assert!(
            total < 1024 * 1024,
            "10 MiB unallocated sparse file should use < 1 MiB physical blocks, got {}",
            total
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancellation_aborts_scan_cleanly() {
        let dir = make_temp_dir("cancel");
        fs::write(dir.join("a.txt"), b"data").unwrap();

        let cache = ScanCache::new();
        let session = cache.begin_scan(Some("cancelled".to_string()));
        cache.cancel_active_scan("cancelled");

        let mut scanner = Scanner::new();
        let res = scanner.scan(&dir.to_string_lossy(), None, &session);
        assert!(matches!(res, Err(ref e) if e == "Scan cancelled"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pause_resume_and_cancel_while_paused_work_cleanly() {
        let cache = ScanCache::new();
        let session = cache.begin_scan(Some("pause-test".to_string()));

        // 1. Pause blocks wait_if_paused until resume() is called
        cache.pause_active_scan("pause-test");
        let s1 = Arc::clone(&session);
        let handle1 = std::thread::spawn(move || s1.wait_if_paused());
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!handle1.is_finished(), "wait_if_paused should block while paused");
        cache.resume_active_scan("pause-test");
        assert!(
            !handle1.join().unwrap(),
            "resumed wait_if_paused must return false (not cancelled)"
        );

        // 2. Calling cancel() while paused wakes wait_if_paused immediately and returns true
        cache.pause_active_scan("pause-test");
        let s2 = Arc::clone(&session);
        let handle2 = std::thread::spawn(move || s2.wait_if_paused());
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!handle2.is_finished(), "wait_if_paused should block while paused");
        cache.cancel_active_scan("pause-test");
        assert!(
            handle2.join().unwrap(),
            "cancelled wait_if_paused while paused must wake and return true"
        );
    }
}
