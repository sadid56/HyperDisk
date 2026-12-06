import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { showToast } from "../providers/ToastProvider";
import type { FileNode, ProgressPayload, ScanCompletePayload, ScanDeltaPayload, ScanErrorPayload } from "../types";
import { getFullPath } from "../utils/pathUtils";

const FLUSH_INTERVAL_MS = 100;
const FOLDER_LOADING_DELAY_MS = 120;

interface ScanStream {
  deltas: ScanDeltaPayload[];
  listeners: Array<() => void>;
  flushTimer: number | null;
  lastFlush: number;
  launch: Promise<void> | null;
}

interface ScanTree {
  id: string;
  nodes: FileNode[];
  removed: Set<number>;
  loadedFolders: Set<number>;
  folderTimers: Map<number, number | null>;
  stream: ScanStream | null;
}

function closeStream(tree: ScanTree) {
  const stream = tree.stream;
  if (!stream) return;

  tree.stream = null;
  if (stream.flushTimer !== null) window.clearTimeout(stream.flushTimer);
  stream.listeners.forEach((unlisten) => unlisten());
}

function cancelNativeScan(tree: ScanTree, stream: ScanStream) {
  // Acknowledgement means Rust has registered this scan's cancellation flag.
  if (stream.launch) {
    void stream.launch
      .then(() => invoke("cancel_active_scan", { scanId: tree.id }))
      .catch(() => {});
  }
}

function isRemoved(tree: ScanTree, id: number) {
  for (let node = tree.nodes[id]; node; node = tree.nodes[node.parentId ?? -1]) {
    if (tree.removed.has(node.id)) return true;
  }
  return false;
}

function snapshotTree(tree: ScanTree): FileNode[] {
  const snapshot = tree.nodes.slice();
  if (tree.removed.size === 0) return snapshot;

  const sizeDeductions = new Map<number, number>();
  for (const id of tree.removed) {
    const node = tree.nodes[id];
    const parentId = node.parentId;
    // An already removed ancestor accounts for this entire subtree.
    if (parentId != null && isRemoved(tree, parentId)) continue;

    if (parentId != null) {
      const parent = snapshot[parentId];
      snapshot[parentId] = { ...parent, childIds: parent.childIds.filter((childId) => childId !== id) };
    }
    for (let ancestor = tree.nodes[parentId ?? -1]; ancestor; ancestor = tree.nodes[ancestor.parentId ?? -1]) {
      sizeDeductions.set(ancestor.id, (sizeDeductions.get(ancestor.id) ?? 0) + node.size);
    }

    const pending = [id];
    while (pending.length > 0) {
      const childId = pending.pop()!;
      const child = snapshot[childId];
      if (!child) continue;
      delete snapshot[childId];
      for (const descendantId of child.childIds) pending.push(descendantId);
    }
  }
  for (const [id, size] of sizeDeductions) {
    snapshot[id] = { ...snapshot[id], size: Math.max(0, snapshot[id].size - size) };
  }
  return snapshot;
}

function applyDeltas(tree: ScanTree, stream: ScanStream) {
  const deltas = stream.deltas;
  stream.deltas = [];
  let changed = false;

  for (const { added, updated } of deltas) {
    for (const node of added) {
      tree.nodes[node.id] = { ...node, parentId: node.parentId ?? null, childIds: node.childIds ?? [] };
      changed = true;
    }
    for (const node of updated) {
      const previous = tree.nodes[node.id];
      const childIds = tree.loadedFolders.has(node.id)
        ? previous.childIds
        : node.childIds ?? previous?.childIds ?? [];
      tree.nodes[node.id] = {
        ...previous,
        ...node,
        parentId: node.parentId ?? previous?.parentId ?? null,
        childIds,
      };
      changed = true;
    }
  }
  return changed;
}

export function useScanner() {
  const [flatNodes, setFlatNodes] = useState<FileNode[]>([]);
  const [currentId, setCurrentId] = useState<number | null>(null);
  const [breadcrumbIds, setBreadcrumbIds] = useState<number[]>([]);
  const [isScanning, setIsScanning] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [loadingFolders, setLoadingFolders] = useState<number[]>([]);
  const [scanCount, setScanCount] = useState(0);
  const [scanStatusPath, setScanStatusPath] = useState("");
  const [hoveredId, setHoveredId] = useState<number | null>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [searchQuery, setSearchQuery] = useState("");

  const treeRef = useRef<ScanTree | null>(null);
  const pendingLaunchRef = useRef<Promise<void> | null>(null);

  const setHoveredNode = useCallback((node: FileNode | null) => setHoveredId(node?.id ?? null), []);
  const setSelectedNode = useCallback((node: FileNode | null) => setSelectedId(node?.id ?? null), []);

  const flushDeltas = useCallback((tree: ScanTree, stream: ScanStream) => {
    const hadRoot = Boolean(tree.nodes[0]);
    if (!applyDeltas(tree, stream)) return;

    setFlatNodes(snapshotTree(tree));
    if (!hadRoot && tree.nodes[0]) {
      setCurrentId(0);
      setBreadcrumbIds([0]);
      setSelectedId(0);
    }
  }, []);

  const finishStream = useCallback((tree: ScanTree, stream: ScanStream) => {
    flushDeltas(tree, stream);
    closeStream(tree);
    setIsScanning(false);
    setIsPaused(false);
  }, [flushDeltas]);

  const discardTree = useCallback(() => {
    const tree = treeRef.current;
    treeRef.current = null;
    if (!tree) return;

    if (tree.stream) {
      cancelNativeScan(tree, tree.stream);
      closeStream(tree);
    }
    for (const timer of tree.folderTimers.values()) {
      if (timer !== null) window.clearTimeout(timer);
    }
  }, []);

  const resetView = useCallback(() => {
    setFlatNodes([]);
    setCurrentId(null);
    setBreadcrumbIds([]);
    setHoveredId(null);
    setSelectedId(null);
    setScanCount(0);
    setIsPaused(false);
    setLoadingFolders([]);
  }, []);

  const startScan = useCallback(async (targetPath: string) => {
    discardTree();
    resetView();

    const stream: ScanStream = { deltas: [], listeners: [], flushTimer: null, lastFlush: -Infinity, launch: null };
    const tree: ScanTree = {
      id: crypto.randomUUID(),
      nodes: [],
      removed: new Set(),
      loadedFolders: new Set(),
      folderTimers: new Map(),
      stream,
    };
    treeRef.current = tree;
    setIsScanning(true);
    setIsPaused(false);
    setScanStatusPath("Initializing scan...");

    const isCurrent = () => treeRef.current === tree && tree.stream === stream;
    const accepts = (scanId?: string) => scanId === tree.id && isCurrent();
    const keepListener = (unlisten: () => void) => {
      if (isCurrent()) stream.listeners.push(unlisten);
      else unlisten();
    };

    try {
      await Promise.all([
        listen<ProgressPayload>("scan-progress", ({ payload }) => {
          if (!accepts(payload.scanId)) return;
          setScanStatusPath(payload.path);
          setScanCount(payload.count);
        }).then(keepListener),
        listen<ScanDeltaPayload>("scan-delta", ({ payload }) => {
          if (!accepts(payload.scanId)) return;
          stream.deltas.push(payload);
          if (stream.flushTimer !== null) return;

          const wait = Math.max(0, FLUSH_INTERVAL_MS - (performance.now() - stream.lastFlush));
          stream.flushTimer = window.setTimeout(() => {
            stream.flushTimer = null;
            stream.lastFlush = performance.now();
            flushDeltas(tree, stream);
          }, wait);
        }).then(keepListener),
        listen<ScanCompletePayload>("scan-complete", ({ payload }) => {
          if (!accepts(payload.scanId)) return;
          finishStream(tree, stream);
          setScanCount(payload.count);
          setScanStatusPath(payload.skipped ? `${payload.skipped} protected entries skipped` : "Scan complete");
        }).then(keepListener),
        listen<ScanErrorPayload>("scan-error", ({ payload }) => {
          if (!accepts(payload.scanId)) return;
          finishStream(tree, stream);
          showToast({ message: "Scan Error", description: payload.message, type: "error" });
        }).then(keepListener),
      ]);
      if (!isCurrent()) return;

      // Preserve start order until Rust has registered the previously requested scan.
      if (pendingLaunchRef.current) await pendingLaunchRef.current.catch(() => {});
      if (!isCurrent()) return;

      const launch = invoke<void>("scan_folder_live", { targetPath, scanId: tree.id });
      stream.launch = launch;
      pendingLaunchRef.current = launch;
      try {
        await launch;
      } finally {
        if (pendingLaunchRef.current === launch) pendingLaunchRef.current = null;
      }
    } catch (error) {
      if (!isCurrent()) return;
      finishStream(tree, stream);
      throw error;
    }
  }, [discardTree, finishStream, flushDeltas, resetView]);

  const selectFolderDialog = useCallback(async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string" && selected) await startScan(selected);
  }, [startScan]);

  const scanHomeFolder = useCallback(async () => {
    try {
      const home = await invoke<string>("get_home_folder");
      if (home) await startScan(home);
    } catch (error) {
      console.error("Failed to scan home folder:", error);
    }
  }, [startScan]);

  const navigateTo = useCallback(async (nodeId: number) => {
    const tree = treeRef.current;
    const target = tree?.nodes[nodeId];
    if (!tree || !target || isRemoved(tree, nodeId)) return;

    const trail: number[] = [];
    for (let node: FileNode | undefined = target; node; node = tree.nodes[node.parentId ?? -1]) {
      trail.push(node.id);
    }
    setCurrentId(nodeId);
    setBreadcrumbIds(trail.reverse());
    setHoveredId(null);
    setSelectedId(nodeId);

    // The live stream already supplies the root's children, including an empty root.
    if (nodeId === 0 || !target.isDirectory || target.isSymlink || target.childIds.length > 0
      || tree.loadedFolders.has(nodeId) || tree.folderTimers.has(nodeId)) return;

    const timer = window.setTimeout(() => {
      tree.folderTimers.set(nodeId, null);
      setLoadingFolders((ids) => [...ids, nodeId]);
    }, FOLDER_LOADING_DELAY_MS);
    tree.folderTimers.set(nodeId, timer);

    try {
      const children = await invoke<FileNode[]>("scan_directory_shallow", {
        scanId: tree.id,
        targetPath: getFullPath(nodeId, tree.nodes),
        parentId: nodeId,
      });
      if (treeRef.current !== tree || isRemoved(tree, nodeId)) return;

      const parent = tree.nodes[nodeId];
      tree.loadedFolders.add(nodeId);
      if (children.length === 0) return;

      tree.nodes[nodeId] = { ...parent, childIds: children.map((child) => child.id) };
      for (const child of children) {
        tree.nodes[child.id] = { ...child, childIds: child.childIds ?? [] };
      }
      setFlatNodes(snapshotTree(tree));
    } catch (error) {
      if (treeRef.current !== tree || isRemoved(tree, nodeId)) return;
      showToast({ message: "Scan Error", description: String(error), type: "error" });
    } finally {
      window.clearTimeout(timer);
      tree.folderTimers.delete(nodeId);
      if (treeRef.current === tree) {
        setLoadingFolders((ids) => ids.filter((id) => id !== nodeId));
      }
    }
  }, []);

  const prepareRemoval = useCallback((nodeId: number) => {
    const tree = treeRef.current;
    const node = tree?.nodes[nodeId];
    if (!tree || !node || nodeId === 0 || isRemoved(tree, nodeId)) return null;
    const path = getFullPath(nodeId, tree.nodes);
    return {
      name: node.name,
      path,
      async moveToTrash() {
        if (treeRef.current !== tree) throw new Error("The scan changed. Select the item again.");
        await invoke("delete_target_item", { targetPath: path });
        if (treeRef.current !== tree) return;
        tree.removed.add(nodeId);
        setFlatNodes(snapshotTree(tree));
      },
    };
  }, []);

  const pauseScan = useCallback(() => {
    const tree = treeRef.current;
    const stream = tree?.stream;
    if (!tree || !stream) return;

    setIsPaused(true);
    setScanStatusPath("Scan paused");
    if (stream.launch) {
      void stream.launch
        .then(() => {
          if (treeRef.current === tree && tree.stream === stream) {
            return invoke("pause_active_scan", { scanId: tree.id });
          }
        })
        .catch(() => {});
    }
  }, []);

  const resumeScan = useCallback(() => {
    const tree = treeRef.current;
    const stream = tree?.stream;
    if (!tree || !stream) return;

    setIsPaused(false);
    setScanStatusPath("Resuming scan...");
    if (stream.launch) {
      void stream.launch
        .then(() => {
          if (treeRef.current === tree && tree.stream === stream) {
            return invoke("resume_active_scan", { scanId: tree.id });
          }
        })
        .catch(() => {});
    }
  }, []);

  const resetToDashboard = useCallback(() => {
    discardTree();
    resetView();
    setIsScanning(false);
    setIsPaused(false);
    setScanStatusPath("");
  }, [discardTree, resetView]);

  const activeNode = flatNodes[currentId ?? 0] ?? null;
  const parentId = activeNode?.parentId;
  const navigateParent = useCallback(() => {
    if (parentId != null) void navigateTo(parentId);
  }, [parentId, navigateTo]);

  useEffect(() => discardTree, [discardTree]);

  return {
    flatNodes,
    currentId,
    breadcrumbIds,
    isScanning,
    isPaused,
    isLoadingFolder: currentId !== null && loadingFolders.includes(currentId),
    scanCount,
    scanStatusPath,
    hoveredNode: hoveredId === null ? null : flatNodes[hoveredId] ?? null,
    setHoveredNode,
    selectedNode: selectedId === null ? null : flatNodes[selectedId] ?? null,
    setSelectedNode,
    searchQuery,
    setSearchQuery,
    startScan,
    pauseScan,
    resumeScan,
    selectFolderDialog,
    scanHomeFolder,
    navigateTo,
    navigateParent,
    prepareRemoval,
    resetToDashboard,
    activeNode,
  };
}
