import React, { useState, useCallback, useEffect } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Trash2, HardDrive, AlertCircle, Sparkles, Cpu, Folder, File, FileText, Package, Image, ShieldAlert, Globe, Download } from "lucide-react";
import { formatBytes } from "../utils/formatters";
import { Button } from "../components/ui/Button";
import { CleanupSuggestion, CleanupResult, DirectoryEntry } from "../types";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { showToast } from "../providers/ToastProvider";
import { AlertModal } from "../components/ui/AlertModal";
import { Tabs } from "../components/ui/Tabs";
import { FdaNoticeBanner } from "../components/common/FdaNoticeBanner";
import { CleanupItemCard } from "../features/cleanup/CleanupItemCard";
import { DevBloatPanel } from "../features/cleanup/DevBloatPanel";
import { Skeleton } from "../components/ui/Skeleton";
import {
  CleanupHeaderStatsSkeleton,
  CleanupListSkeleton,
  CleanupDetailsSkeleton,
} from "../features/cleanup/CleanupSkeleton";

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
  const [cleaningId, setCleaningId] = useState<string | null>(null);
  const [cleaningLabel, setCleaningLabel] = useState<string>("");
  const [deletingSingleName, setDeletingSingleName] = useState<string | null>(null);
  const [cleanupProgress, setCleanupProgress] = useState<CleanupProgress | null>(null);
  const [confirmTarget, setConfirmTarget] = useState<{ id: string; title: string } | null>(null);
  const [detailsTarget, setDetailsTarget] = useState<{ id: string; title: string } | null>(null);
  const [individualDeleteTarget, setIndividualDeleteTarget] = useState<{ path: string; name: string } | null>(null);

  const isBusy = cleaningId !== null || deletingSingleName !== null;

  const detailsQuery = useQuery({
    queryKey: ["cleanup-details", detailsTarget?.id],
    queryFn: () => invoke<DirectoryEntry[]>("fetch_cleanup_details", { id: detailsTarget!.id }),
    enabled: Boolean(detailsTarget?.id),
    staleTime: 15_000,
  });

  const detailsList = detailsQuery.data ?? [];
  const loadingDetails = detailsQuery.isPending || detailsQuery.isFetching;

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
      if (detailsTarget?.id === vars.id) {
        setDetailsTarget(null);
      }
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

  const handleOpenDetails = (id: string, title: string) => {
    setDetailsTarget({ id, title });
  };

  const handleIndividualDelete = useCallback((path: string, name: string) => {
    setIndividualDeleteTarget({ path, name });
  }, []);

  const getIcon = (id: string) => {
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
  };

  const visibleSuggestions = cleanupSuggestions.filter((item) => item.size > 0);
  const totalReclaimable = visibleSuggestions.reduce((sum, item) => sum + item.size, 0);

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-6'>
        <div className='flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-surface-border pb-4'>
          <div className='space-y-2'>
            <div>
              <h2 className='text-lg font-semibold text-text-primary'>Smart Cleanup</h2>
              <p className='text-xs text-text-secondary mt-0.5'>
                Free up space by clearing system caches, heavy app folders, and temporary files.
              </p>
            </div>
            <Tabs
              items={[
                { id: "system", label: "System Junk" },
                { id: "dev", label: "Heavy Folders" },
              ]}
              value={activeTab}
              onChange={(val) => setActiveTab(val as "system" | "dev")}
              size='md'
            />
          </div>
          {activeTab === "system" &&
            (loading ? (
              <CleanupHeaderStatsSkeleton />
            ) : (
              visibleSuggestions.length > 0 && (
                <div className='flex items-center gap-3 shrink-0'>
                  <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                    <span className='text-text-secondary mr-1.5'>Items:</span>
                    <span className='font-semibold text-text-primary font-mono'>{visibleSuggestions.length}</span>
                  </div>
                  <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                    <span className='text-text-secondary mr-1.5'>Reclaimable:</span>
                    <span className='font-semibold text-accent font-mono'>{formatBytes(totalReclaimable)}</span>
                  </div>
                </div>
              )
            ))}
        </div>

        {activeTab === "dev" ? (
          <DevBloatPanel />
        ) : (
          <>
            <FdaNoticeBanner />
            {isBusy && !detailsTarget && (
              <div className='rounded-xl border border-accent/30 bg-surface p-4 space-y-2.5 animate-in fade-in duration-150'>
                <div className='flex items-center justify-between gap-3'>
                  <div className='min-w-0'>
                    <p className='text-xs font-semibold text-text-primary truncate'>
                      Cleaning {cleaningLabel || deletingSingleName}...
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
              <EmptyState message='No cleanup recommendations at this time.' />
            ) : (
              <div className='space-y-3'>
                {visibleSuggestions.map((item, idx) => (
                  <CleanupItemCard
                    key={idx}
                    item={item}
                    cleaningId={isBusy ? (cleaningId || "__busy__") : null}
                    onOpenDetails={handleOpenDetails}
                    onCleanClick={(id, title) => setConfirmTarget({ id, title })}
                    getIcon={getIcon}
                  />
                ))}
              </div>
            )}
          </>
        )}
      </div>


      {/* Confirmation Modal */}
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

      {/* Details Inspector Modal Overlay */}
      {detailsTarget && (
        <div className='fixed inset-0 z-50 flex items-center justify-center p-4 bg-background/80 backdrop-blur-md animate-in fade-in duration-150 select-none'>
          <div className='w-full max-w-2xl bg-surface border border-surface-border rounded-2xl shadow-2xl p-6 flex flex-col max-h-[80vh]'>
            {/* Modal Header */}
            <div className='flex items-center justify-between border-b border-surface-border pb-4 shrink-0'>
              <div className='flex items-center gap-3'>
                <div className='w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border text-text-secondary flex items-center justify-center'>
                  <HardDrive className='w-4.5 h-4.5' />
                </div>
                <div>
                  <h3 className='text-sm font-semibold text-text-primary'>{detailsTarget.title} Contents</h3>
                  <p className='text-[11px] text-text-secondary font-medium'>Showing largest files and folders inside that directory.</p>
                </div>
              </div>
              <button
                disabled={isBusy}
                onClick={() => {
                  if (isBusy) return;
                  setDetailsTarget(null);
                }}
                className='text-[11px] font-semibold text-text-secondary hover:text-text-primary bg-surface-subtle border border-surface-border hover:border-border-strong px-3 py-1 rounded-lg transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed'
              >
                Close
              </button>
            </div>

            {isBusy && (
              <div className='mt-4 rounded-xl border border-accent/30 bg-surface-subtle p-3.5 space-y-2 shrink-0'>
                <div className='flex items-center justify-between gap-3'>
                  <div className='min-w-0'>
                    <p className='text-xs font-semibold text-text-primary truncate'>
                      Cleaning {deletingSingleName || cleaningLabel}...
                    </p>
                    <p className='text-[11px] text-text-secondary font-mono truncate mt-0.5'>
                      {cleanupProgress?.currentItem
                        ? `${cleanupProgress.currentItem} (${cleanupProgress.current}/${cleanupProgress.total})`
                        : "Preparing items..."}
                    </p>
                  </div>
                  <span className='text-sm font-bold font-mono text-accent shrink-0'>
                    {cleanupProgress?.percent ?? 0}%
                  </span>
                </div>
                <div className='h-1.5 w-full rounded-full bg-track overflow-hidden'>
                  <div
                    className='h-full rounded-full bg-accent-emphasis transition-all duration-200'
                    style={{ width: `${cleanupProgress?.percent ?? 0}%` }}
                  />
                </div>
              </div>
            )}

            {/* Modal Body (Scrollable Files List) */}
            <div className='flex-1 overflow-y-auto py-4 space-y-2 scrollbar-none min-h-62.5'>
              {loadingDetails ? (
                <CleanupDetailsSkeleton />
              ) : detailsList.length === 0 ? (
                <div className='text-center py-16 text-text-muted text-xs font-semibold'>This directory is currently empty.</div>
              ) : (
                detailsList.map((entry, idx) => (
                  <div
                    key={idx}
                    className='flex items-center justify-between p-3 rounded-xl border border-surface-border bg-surface-subtle hover:border-border-strong transition-colors gap-4'
                  >
                    <div className='min-w-0 flex-1 flex items-center gap-3'>
                      <div
                        className={`w-8 h-8 rounded-lg border flex items-center justify-center shrink-0 ${
                          entry.isDirectory
                            ? "bg-surface border-surface-border text-accent"
                            : "bg-surface border-surface-border text-text-muted"
                        }`}
                      >
                        {entry.isDirectory ? <Folder className='w-4 h-4' /> : <File className='w-4 h-4' />}
                      </div>
                      <div className='min-w-0 flex-1'>
                        <h4 className='text-xs font-semibold text-text-primary truncate' title={entry.name}>
                          {entry.name}
                        </h4>
                        <p className='text-[10px] text-text-muted font-mono truncate mt-0.5'>{entry.path}</p>
                      </div>
                    </div>

                    <div className='flex items-center gap-4 shrink-0'>
                      <span className='text-xs font-bold font-mono text-text-secondary'>{formatBytes(entry.size)}</span>
                      <Button
                        variant='ghost'
                        size='icon-sm'
                        disabled={isBusy}
                        onClick={() => handleIndividualDelete(entry.path, entry.name)}
                        className='text-text-muted hover:text-danger border border-transparent hover:border-danger/20 hover:bg-danger/10 rounded-lg'
                        title='Delete file permanently'
                      >
                        <Trash2 className='w-3.5 h-3.5' />
                      </Button>
                    </div>
                  </div>
                ))
              )}
            </div>

            {/* Modal Footer */}
            <div className='border-t border-surface-border pt-4 flex items-center justify-between shrink-0'>
              {loadingDetails ? (
                <Skeleton width={110} height={12} rounded='sm' />
              ) : (
                <span className='text-[11px] text-text-secondary font-medium font-mono'>
                  {detailsList.length > 0 ? `${detailsList.length} items cataloged` : "Empty directory"}
                </span>
              )}
              <Button
                variant='danger'
                disabled={detailsList.length === 0 || isBusy}
                isLoading={cleaningId === detailsTarget.id}
                onClick={() => handleCleanup(detailsTarget.id, detailsTarget.title)}
                size='sm'
              >
                {cleaningId === detailsTarget.id ? `Cleaning (${cleanupProgress?.percent ?? 0}%)` : "Proceed to Clean Up"}
              </Button>
            </div>
          </div>
        </div>
      )}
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
            if (detailsTarget) {
              queryClient.invalidateQueries({ queryKey: ["cleanup-details", detailsTarget.id] });
            }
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
            onRefresh(); // Restore list on failure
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
