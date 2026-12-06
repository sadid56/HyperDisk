import React, { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useNavigate, useLocation } from "react-router-dom";
import { useScanner } from "./hooks/useScanner";
import { useSystemDrives } from "./hooks/useSystemDrives";
import { ContextMenu } from "./features/analyzer/ContextMenu";
import { AlertModal } from "./components/ui/AlertModal";
import { SearchModal } from "./components/global/SearchModal";
import { FdaOnboardingScreen } from "./components/global/FdaOnboardingScreen";
import { ToastProvider, showToast } from "./providers/ToastProvider";
import { AppRoutes } from "./routes/AppRoutes";
import { useAutoUpdater } from "./hooks/useAutoUpdater";
import { UpdateModal } from "./components/global/UpdateModal";
import { FileNode } from "./types";
import { isMacPlatform } from "./utils/pathUtils";
import { useToolsData } from "./hooks/useToolsData";
import { useProtectedPath } from "./hooks/useProtectedPath";
import { useFullDiskAccess } from "./hooks/useFullDiskAccess";
import { useScanHistory } from "./hooks/useScanHistory";
import { LeftSidebar } from "./layout/LeftSidebar";
import { AlertTriangle, ShieldAlert } from "lucide-react";
import { Header } from "./layout/Header";

export const App: React.FC = () => {
  const updater = useAutoUpdater();
  const { updateAvailable } = updater;
  const {
    flatNodes,
    currentId,
    breadcrumbIds,
    isScanning,
    isPaused,
    scanCount,
    scanStatusPath,
    isLoadingFolder,
    hoveredNode,
    setHoveredNode,
    selectedNode,
    setSelectedNode,
    searchQuery,
    startScan,
    pauseScan,
    resumeScan,
    selectFolderDialog,
    navigateTo,
    prepareRemoval,
    resetToDashboard,
    activeNode,
  } = useScanner();

  const hoverTimeoutRef = useRef<number | null>(null);
  const navigate = useNavigate();
  const location = useLocation();
  const [scanOrigin, setScanOrigin] = useState<string>("/");

  const rootPath = flatNodes[0]?.path;
  const { checkFDA, requestFDA, hasFDA, isChecking: isCheckingFDA } = useFullDiskAccess();
  const { addScanPath } = useScanHistory();
  const [fdaSetupSkipped, setFdaSetupSkipped] = useState<boolean>(() => {
    return localStorage.getItem("hyperdisk_fda_dismissed") === "true";
  });

  const isMac = isMacPlatform();
  const showingFdaGate = isMac && !isCheckingFDA && !hasFDA && !fdaSetupSkipped;

  const { drives, folders, loading: drivesLoading, refetch: refetchDrives } = useSystemDrives({
    enabled: !isMac || (!isCheckingFDA && !showingFdaGate),
    allowProtectedSizes: !isMac || hasFDA,
  });
  const {
    largeFiles,
    cleanupSuggestions,
    duplicateGroups,
    largeFilesTarget,
    largeFilesMinMb,
    duplicatesTarget,
    largeFilesLoading,
    cleanupLoading,
    duplicatesLoading,
    refetchLargeFiles,
    refetchDuplicates,
    refetchCleanup,
    toolError,
  } = useToolsData(location.pathname);

  const [contextMenu, setContextMenu] = useState<{ x: number; y: number; node: FileNode } | null>(null);
  const [pendingDeleteNode, setPendingDeleteNode] = useState<ReturnType<typeof prepareRemoval>>(null);
  const { isProtected: trashIsProtected } = useProtectedPath(pendingDeleteNode?.path);
  const [isDeleting, setIsDeleting] = useState<boolean>(false);
  const [isSearchOpen, setIsSearchOpen] = useState<boolean>(false);

  useEffect(() => {
    document.documentElement.classList.add("dark");
    const unlistenPromise = listen<string>("tray-navigate", (event) => {
      if (event.payload) {
        navigate(event.payload);
      }
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [navigate]);

  // Synchronize Settings to Tauri Backend on Startup
  useEffect(() => {
    const initBackendSettings = async () => {
      try {
        const auto = localStorage.getItem("hyperdisk_auto_start") === "true";
        const tray = localStorage.getItem("hyperdisk_system_tray") !== "false";
        const disk = localStorage.getItem("hyperdisk_disk_monitor") !== "false";

        await invoke("apply_background_settings", {
          settings: {
            auto_start: auto,
            system_tray: tray,
            disk_monitor: disk,
          },
        });
      } catch (err) {
        console.error("Failed to initialize background settings:", err);
      }
    };
    initBackendSettings();
  }, []);

  const handleScanPath = useCallback(
    async (path: string) => {
      try {
        if (location.pathname !== "/analyzer") {
          setScanOrigin(location.pathname);
        }
        navigate("/analyzer");
        let finalPath = path;
        if (path.startsWith("~")) {
          const home = await invoke<string>("get_home_folder");
          finalPath = path.replace("~", home);
        }
        await startScan(finalPath);
        addScanPath(finalPath);
      } catch (err: any) {
        showToast({ message: "Scan Error", description: err?.message || String(err), type: "error" });
      }
    },
    [navigate, startScan, location.pathname, addScanPath],
  );

  const handleContextMenu = useCallback((e: React.MouseEvent, node: FileNode) => {
    e.preventDefault();
    setContextMenu({ x: e.clientX, y: e.clientY, node });
  }, []);

  const handleReveal = useCallback(async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({ message: "Reveal Failed", description: err || "Could not open file manager", type: "error" });
    }
  }, []);

  const handleOpenInTerminal = useCallback(async (path: string) => {
    try {
      await invoke("open_in_terminal", { targetPath: path });
    } catch (err: any) {
      showToast({ message: "Terminal Failed", description: err || "Could not open terminal", type: "error" });
    }
  }, []);

  const handleConfirmDelete = useCallback(async () => {
    if (!pendingDeleteNode || isDeleting) return;
    const node = pendingDeleteNode;
    setIsDeleting(true);
    try {
      await node.moveToTrash();
      setPendingDeleteNode(null);
      refetchDrives();

      showToast({ message: "Moved to Trash", description: `Successfully deleted "${node.name}"`, type: "success" });
    } catch (err: any) {
      showToast({ message: "Deletion Failed", description: err || "Failed to move item to trash", type: "error" });
      refetchDrives();
    } finally {
      setIsDeleting(false);
    }
  }, [pendingDeleteNode, isDeleting, refetchDrives]);

  const handleSelectFolder = useCallback(() => {
    if (location.pathname !== "/analyzer") {
      setScanOrigin(location.pathname);
    }
    navigate("/analyzer");
    selectFolderDialog();
  }, [navigate, selectFolderDialog, location.pathname]);

  const handleBackToOrigin = useCallback(() => {
    navigate(scanOrigin);
    resetToDashboard();
  }, [navigate, scanOrigin, resetToDashboard]);

  const handleDashboard = useCallback(() => {
    resetToDashboard();
  }, [resetToDashboard]);

  const handleRescan = useCallback(() => {
    rootPath && startScan(rootPath);
  }, [rootPath, startScan]);

  const handleOpenSearchModal = useCallback(() => {
    setIsSearchOpen(true);
  }, []);

  const handleCloseSearchModal = useCallback(() => {
    setIsSearchOpen(false);
  }, []);

  const handleHoverNode = useCallback(
    (node: FileNode | null) => {
      if (hoverTimeoutRef.current !== null) {
        cancelAnimationFrame(hoverTimeoutRef.current);
      }
      hoverTimeoutRef.current = requestAnimationFrame(() => {
        setHoveredNode(node);
        hoverTimeoutRef.current = null;
      });
    },
    [setHoveredNode],
  );

  // Clean up any pending animation frames on unmount
  useEffect(() => {
    return () => {
      if (hoverTimeoutRef.current !== null) {
        cancelAnimationFrame(hoverTimeoutRef.current);
      }
    };
  }, []);

  useEffect(() => {
    const suppressContextMenu = (e: MouseEvent) => e.preventDefault();
    window.addEventListener("contextmenu", suppressContextMenu);
    return () => window.removeEventListener("contextmenu", suppressContextMenu);
  }, []);

  const handleSelectNode = useCallback(
    (node: FileNode | null) => {
      setSelectedNode(node);
    },
    [setSelectedNode],
  );

  const handleNavigateTo = useCallback(
    (id: number) => {
      navigateTo(id);
    },
    [navigateTo],
  );

  const handleCloseContextMenu = useCallback(() => {
    setContextMenu(null);
  }, []);

  const handlePendingDelete = useCallback((node: FileNode) => {
    setPendingDeleteNode(prepareRemoval(node.id));
  }, [prepareRemoval]);

  const handleCopyPathClipboard = useCallback((path: string) => {
    navigator.clipboard.writeText(path);
    showToast({ message: "Copied", description: "Path copied to clipboard", type: "success" });
  }, []);

  const handleCancelDelete = useCallback(() => {
    setPendingDeleteNode(null);
  }, []);

  const hasScanData = flatNodes.length > 0;

  if (isMac && isCheckingFDA) {
    return <div className='h-screen w-screen bg-background select-none' />;
  }

  if (showingFdaGate) {
    return (
      <FdaOnboardingScreen
        onCheckStatus={checkFDA}
        onOpenSettings={requestFDA}
        onSkip={() => {
          localStorage.setItem("hyperdisk_fda_dismissed", "true");
          setFdaSetupSkipped(true);
        }}
      />
    );
  }

  return (
    <div className='h-screen w-screen flex bg-background text-text-primary overflow-hidden font-sans select-none'>
      {/* Left Sidebar navigation component */}
      <LeftSidebar onDashboard={handleDashboard} />

      {/* ─── MAIN COLUMN ──────────────────────────────────────────────────── */}
      <main className='flex-1 flex flex-col min-w-0 bg-background'>
        {/* Top Header Bar */}
        <Header
          onSelectFolder={handleSelectFolder}
          onDashboard={handleDashboard}
          onOpenSearchModal={handleOpenSearchModal}
          isScanning={isScanning}
          hasScanData={hasScanData}
          updateAvailable={updateAvailable}
          onRefresh={() => {
            if (location.pathname === "/cleanup") {
              refetchCleanup();
            }
            refetchDrives();
            handleRescan();
          }}
        />

        {/* Dynamic App Content Route */}
        <AppRoutes
          toolError={toolError}
          isLoadingFolder={isLoadingFolder}
          isScanning={isScanning}
          isPaused={isPaused}
          hasScanData={hasScanData}
          scanCount={scanCount}
          scanStatusPath={scanStatusPath}
          flatNodes={flatNodes}
          currentId={currentId}
          breadcrumbIds={breadcrumbIds}
          hoveredNode={hoveredNode}
          selectedNode={selectedNode}
          activeNode={activeNode}
          searchQuery={searchQuery}
          onHoverNode={handleHoverNode}
          onSelectNode={handleSelectNode}
          onNavigate={handleNavigateTo}
          onContextMenu={handleContextMenu}
          onScanPath={handleScanPath}
          onPauseScan={pauseScan}
          onResumeScan={resumeScan}
          onSelectFolder={handleSelectFolder}
          onBackToOrigin={handleBackToOrigin}
          updater={updater}
          drives={drives}
          folders={folders}
          drivesLoading={drivesLoading}
          largeFiles={largeFiles}
          cleanupSuggestions={cleanupSuggestions}
          duplicateGroups={duplicateGroups}
          largeFilesTarget={largeFilesTarget}
          largeFilesMinMb={largeFilesMinMb}
          duplicatesTarget={duplicatesTarget}
          largeFilesLoading={largeFilesLoading}
          cleanupLoading={cleanupLoading}
          duplicatesLoading={duplicatesLoading}
          onRefreshLargeFiles={refetchLargeFiles}
          onRefreshDuplicates={refetchDuplicates}
          onRefreshCleanup={refetchCleanup}
        />
      </main>

      {/* Modal overlays */}
      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          node={contextMenu.node}
          flatNodes={flatNodes}
          onClose={handleCloseContextMenu}
          onNavigate={handleNavigateTo}
          onReveal={handleReveal}
          onDelete={handlePendingDelete}
          onCopyPath={handleCopyPathClipboard}
          onOpenInTerminal={handleOpenInTerminal}
        />
      )}

      {pendingDeleteNode && (
        <AlertModal
          isOpen={Boolean(pendingDeleteNode)}
          title={trashIsProtected ? "Protected System Directory" : "Move Item to Trash?"}
          subtitle={pendingDeleteNode.name}
          icon={trashIsProtected ? <ShieldAlert className='w-5 h-5' /> : <AlertTriangle className='w-5 h-5' />}
          variant='danger'
          confirmLabel='Confirm Delete'
          cancelLabel='Cancel'
          isLoading={isDeleting}
          confirmDisabled={trashIsProtected}
          onConfirm={handleConfirmDelete}
          onCancel={handleCancelDelete}
          message={
            trashIsProtected ? (
              <div className='p-3 rounded-xl bg-amber-500/10 border border-amber-500/20 text-amber-300 text-xs leading-relaxed space-y-1'>
                <p className='font-semibold flex items-center gap-1.5'>
                  <ShieldAlert className='w-4 h-4 text-amber-400' />
                  Deletion Disabled
                </p>
                <p className='opacity-90'>
                  This path is a critical system directory (
                  <span className='font-mono'>{pendingDeleteNode.path}</span>). Deletion is disabled to protect system
                  integrity.
                </p>
              </div>
            ) : (
              <p className='text-xs text-text-secondary leading-relaxed'>
                Are you sure you want to move <span className='font-semibold text-text-primary'>{pendingDeleteNode.name}</span> to the system
                trash? This item can be restored from your trash bin.
              </p>
            )
          }
        />
      )}

      <SearchModal
        isOpen={isSearchOpen}
        onClose={handleCloseSearchModal}
        flatNodes={flatNodes}
        onNavigate={handleNavigateTo}
        onSelectNode={handleSelectNode}
        onScanPath={handleScanPath}
      />

      <UpdateModal
        isOpen={updater.showModal}
        version={updater.updateInfo?.version || ""}
        body={updater.updateInfo?.body}
        installing={updater.installing}
        progressPercent={updater.progressPercent}
        readyToRestart={updater.readyToRestart}
        error={updater.error}
        canAutoInstall={updater.updateInfo?.canAutoInstall ?? false}
        onConfirm={updater.startUpdate}
        onDownload={updater.openReleasePage}
        onRestart={updater.performRestart}
        onSkip={updater.skipUpdate}
        onRetry={() => updater.startUpdate()}
      />

      <ToastProvider />
    </div>
  );
};
