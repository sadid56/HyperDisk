import React, { useState, useCallback, useEffect, useMemo } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  Trash2,
  HardDrive,
  AlertCircle,
  Sparkles,
  Cpu,
  FileText,
  Package,
  Image,
  ShieldAlert,
  Globe,
  Download,
  Search,
  RefreshCw,
  ChevronsUpDown,
  ChevronsDownUp,
} from "lucide-react";
import { formatBytes } from "../utils/formatters";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { CleanupSuggestion, CleanupResult } from "../types";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { showToast } from "../providers/ToastProvider";
import { AlertModal } from "../components/ui/AlertModal";
import { Tabs } from "../components/ui/Tabs";
import { FdaNoticeBanner } from "../components/common/FdaNoticeBanner";
import { CleanupItemCard } from "../features/cleanup/CleanupItemCard";
import { DevBloatPanel } from "../features/cleanup/DevBloatPanel";
import { CleanupListSkeleton } from "../features/cleanup/CleanupSkeleton";

const EmptyState = ({ message }: { message: string }) => (
  <div className='rounded-xl border border-dashed border-surface-border p-12 flex flex-col items-center justify-center gap-2.5 bg-surface select-none'>
    <AlertCircle className='w-7 h-7 text-text-muted' />
    <p className='text-xs font-medium text-text-secondary text-center'>{message}</p>
  </div>
);

interface CleanupPageProps {
  cleanupSuggestions: CleanupSuggestion[];
  loading: boolean;
  onRefresh: () => void;
}

interface CleanupProgress {
  id: string;
  current: number;
  total: number;
  percent: number;
  currentItem: string;
}

export const CleanupPage: React.FC<CleanupPageProps> = ({ cleanupSuggestions, loading, onRefresh }) => {
  const queryClient = useQueryClient();
  const [activeTab, setActiveTab] = useState<"system" | "dev">("system");
  const [searchTerm, setSearchTerm] = useState<string>("");
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  const [cleaningId, setCleaningId] = useState<string | null>(null);
  const [cleaningLabel, setCleaningLabel] = useState<string>("");
  const [deletingSingleName, setDeletingSingleName] = useState<string | null>(null);
  const [cleanupProgress, setCleanupProgress] = useState<CleanupProgress | null>(null);
  const [confirmTarget, setConfirmTarget] = useState<{ id: string; title: string } | null>(null);
  const [individualDeleteTarget, setIndividualDeleteTarget] = useState<{
    path: string;
    name: string;
    categoryId: string;
  } | null>(null);

  const isBusy = cleaningId !== null || deletingSingleName !== null;

  useEffect(() => {
    const unlistenPromise = listen<CleanupProgress>("cleanup-progress", (event) => {
      setCleanupProgress(event.payload);
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  const cleanupMutation = useMutation({
    mutationFn: ({ id }: { id: string; title: string }) =>
      invoke<CleanupResult>("execute_system_cleanup", { id }),
    onSuccess: (res, vars) => {
      const skippedSuffix = res.skippedCount > 0 ? ` · ${res.skippedCount} in-use skipped` : "";
      showToast({
        message: `Cleaned ${vars.title}`,
        description: `Removed ${res.deletedCount} items (${formatBytes(res.freedBytes)} freed)${skippedSuffix}.`,
        type: "success",
      });
      queryClient.invalidateQueries({ queryKey: ["cleanup-details", vars.id] });
      queryClient.invalidateQueries({ queryKey: ["system-drives"] });
      onRefresh();
    },
    onError: (err, vars) => {
      console.error(err);
      showToast({
        message: `Failed to clean up ${vars.title}.`,
        type: "error",
      });
      onRefresh();
    },
    onSettled: () => {
      setCleaningId(null);
      setCleaningLabel("");
      setCleanupProgress(null);
    },
  });

  const handleCleanup = (id: string, title: string) => {
    setCleaningId(id);
    setCleaningLabel(title);
    setCleanupProgress({ id, current: 0, total: 0, percent: 0, currentItem: "" });
    setConfirmTarget(null);
    cleanupMutation.mutate({ id, title });
  };

  const handleIndividualDelete = useCallback((path: string, name: string, categoryId: string) => {
    setIndividualDeleteTarget({ path, name, categoryId });
  }, []);

  const handleRevealPath = useCallback(async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({
        message: "Reveal Failed",
        description: err?.message || String(err),
        type: "error",
      });
    }
  }, []);

  const handleCopyPath = useCallback((path: string) => {
    navigator.clipboard.writeText(path);
    showToast({ message: "Copied", description: path, type: "success" });
  }, []);

  const getIcon = useCallback((id: string) => {
    const baseColor = "text-text-secondary border-surface-border bg-surface-subtle";
    switch (id) {
      case "trash":
        return { icon: Trash2, color: baseColor };
      case "browser_caches":
        return { icon: Globe, color: baseColor };
      case "caches":
        return { icon: Sparkles, color: baseColor };
      case "gpu_shader_caches":
        return { icon: Cpu, color: baseColor };
      case "downloads":
        return { icon: Download, color: baseColor };
      case "dev_caches":
        return { icon: HardDrive, color: baseColor };
      case "system_logs":
        return { icon: FileText, color: baseColor };
      case "package_caches":
        return { icon: Package, color: baseColor };
      case "thumbnail_caches":
        return { icon: Image, color: baseColor };
      case "crash_reports":
        return { icon: ShieldAlert, color: baseColor };
      default:
        return { icon: AlertCircle, color: baseColor };
    }
  }, []);

  const visibleSuggestions = useMemo(() => {
    const nonEmpty = cleanupSuggestions.filter((item) => item.size > 0);
    const q = searchTerm.trim().toLowerCase();
    if (!q) return nonEmpty;
    return nonEmpty.filter(
      (item) =>
        item.title.toLowerCase().includes(q) ||
        item.desc.toLowerCase().includes(q),
    );
  }, [cleanupSuggestions, searchTerm]);

  const allExpanded =
    visibleSuggestions.length > 0 &&
    visibleSuggestions.every((item) => Boolean(expandedIds[item.id]));

  const toggleExpand = useCallback((id: string) => {
    setExpandedIds((prev) => (prev[id] ? {} : { [id]: true }));
  }, []);

  const toggleExpandAll = useCallback(() => {
    if (allExpanded) {
      setExpandedIds({});
    } else {
      const next: Record<string, boolean> = {};
      for (const item of visibleSuggestions) {
        next[item.id] = true;
      }
      setExpandedIds(next);
    }
  }, [allExpanded, visibleSuggestions]);

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        {/* Search + Tabs Toolbar */}
        <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-border bg-surface p-3.5'>
          {activeTab === "system" ? (
            <Input
              type='text'
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder='Search cleanup items...'
              leftIcon={<Search className='w-3.5 h-3.5' />}
              surface='subtle'
              containerClassName='flex-1 min-w-56 max-w-xs'
            />
          ) : (
            <div />
          )}

          <div className='flex items-center gap-2'>
            <Tabs
              items={[
                { id: "system", label: "System Junk" },
                { id: "dev", label: "Heavy Folders" },
              ]}
              value={activeTab}
              onChange={(val) => setActiveTab(val as "system" | "dev")}
              surface='subtle'
            />

            {activeTab === "system" && visibleSuggestions.length > 0 && !loading && (
              <Button
                variant='outline'
                size='sm'
                onClick={toggleExpandAll}
                leftIcon={
                  allExpanded ? <ChevronsDownUp className='w-3.5 h-3.5' /> : <ChevronsUpDown className='w-3.5 h-3.5' />
                }
                title={allExpanded ? "Collapse all categories" : "Expand all category contents"}
                className='h-8 text-xs'
              >
                {allExpanded ? "Collapse All" : "Expand All"}
              </Button>
            )}

            {activeTab === "system" && (
              <Button
                variant='outline'
                size='icon-sm'
                onClick={onRefresh}
                disabled={loading || isBusy}
                title='Rescan cleanup items'
                aria-label='Rescan cleanup items'
              >
                <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              </Button>
            )}
          </div>
        </div>

        {activeTab === "dev" ? (
          <DevBloatPanel />
        ) : (
          <>
            <FdaNoticeBanner />
            {isBusy && (
              <div className='rounded-xl border border-accent/30 bg-surface p-4 space-y-2.5 animate-in fade-in duration-150'>
                <div className='flex items-center justify-between gap-3'>
                  <div className='min-w-0'>
                    <p className='text-xs font-semibold text-text-primary truncate'>
                      Cleaning {deletingSingleName || cleaningLabel}...
                    </p>
                    <p className='text-[11px] text-text-secondary font-mono truncate mt-0.5'>
                      {cleanupProgress?.currentItem
                        ? `${cleanupProgress.currentItem} (${cleanupProgress.current}/${cleanupProgress.total})`
                        : "Preparing files..."}
                    </p>
                  </div>
                  <span className='text-sm font-bold font-mono text-accent shrink-0'>
                    {cleanupProgress?.percent ?? 0}%
                  </span>
                </div>
                <div className='h-2 w-full rounded-full bg-track overflow-hidden'>
                  <div
                    className='h-full rounded-full bg-accent-emphasis transition-all duration-200'
                    style={{ width: `${cleanupProgress?.percent ?? 0}%` }}
                  />
                </div>
              </div>
            )}

            {loading ? (
              <CleanupListSkeleton />
            ) : visibleSuggestions.length === 0 ? (
              <EmptyState
                message={
                  searchTerm.trim()
                    ? "No cleanup items match your search."
                    : "No cleanup recommendations at this time."
                }
              />
            ) : (
              <div className='space-y-2.5'>
                {visibleSuggestions.map((item) => (
                  <CleanupItemCard
                    key={item.id}
                    item={item}
                    isExpanded={Boolean(expandedIds[item.id])}
                    cleaningId={isBusy ? (cleaningId || "__busy__") : null}
                    onToggleExpand={toggleExpand}
                    onCleanClick={(id, title) => setConfirmTarget({ id, title })}
                    onIndividualDelete={handleIndividualDelete}
                    onRevealPath={handleRevealPath}
                    onCopyPath={handleCopyPath}
                    getIcon={getIcon}
                  />
                ))}
              </div>
            )}
          </>
        )}
      </div>

      {/* Category Confirmation Modal */}
      <AlertModal
        isOpen={Boolean(confirmTarget)}
        title={`Empty ${confirmTarget?.title}?`}
        message={
          <p className='text-xs text-text-secondary leading-relaxed font-medium'>
            Are you sure you want to clean up the <span className='font-semibold text-text-primary'>{confirmTarget?.title}</span>? This action will
            permanently delete these cached or temporary files and cannot be undone.
          </p>
        }
        icon={<Trash2 className='w-5 h-5' />}
        confirmLabel={cleaningId ? "Cleaning..." : "Confirm Clean Up"}
        cancelLabel='Cancel'
        variant='danger'
        isLoading={cleaningId !== null}
        onConfirm={() => {
          if (confirmTarget) {
            handleCleanup(confirmTarget.id, confirmTarget.title);
          }
        }}
        onCancel={() => setConfirmTarget(null)}
      />

      {/* Individual File Deletion Confirmation Modal */}
      <AlertModal
        isOpen={Boolean(individualDeleteTarget)}
        title='Delete Item Permanently?'
        subtitle={individualDeleteTarget?.name}
        message='This will permanently delete this item from your disk. This action cannot be undone.'
        confirmLabel='Delete Permanently'
        cancelLabel='Cancel'
        variant='danger'
        isLoading={false}
        onConfirm={async () => {
          if (!individualDeleteTarget) return;
          const target = individualDeleteTarget;
          setIndividualDeleteTarget(null);
          setDeletingSingleName(target.name);
          setCleanupProgress({ id: target.path, current: 0, total: 1, percent: 0, currentItem: target.name });

          try {
            await invoke("delete_item_permanently", { targetPath: target.path });
            queryClient.invalidateQueries({ queryKey: ["cleanup-details", target.categoryId] });
            queryClient.invalidateQueries({ queryKey: ["system-drives"] });
            showToast({
              message: `Successfully deleted ${target.name}.`,
              type: "success",
            });
            onRefresh();
          } catch (err) {
            console.error(err);
            showToast({
              message: `Failed to delete ${target.name}: ${err}`,
              type: "error",
            });
            onRefresh();
          } finally {
            setDeletingSingleName(null);
            setCleanupProgress(null);
          }
        }}
        onCancel={() => setIndividualDeleteTarget(null)}
      />
    </div>
  );
};
