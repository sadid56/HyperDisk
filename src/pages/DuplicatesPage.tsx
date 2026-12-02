import React, { useState, useMemo } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, FolderOpen, RefreshCw, Search, RotateCcw, Trash2 } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { formatBytes } from "../utils/formatters";
import { getPathBasename } from "../utils/pathUtils";
import { DuplicateGroup, CleanupResult } from "../types";
import { invoke } from "@tauri-apps/api/core";
import { showToast } from "../providers/ToastProvider";
import { AlertModal } from "../components/ui/AlertModal";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Checkbox } from "../components/ui/Checkbox";
import { Input } from "../components/ui/Input";
import { Skeleton } from "../components/ui/Skeleton";
import { FdaNoticeBanner } from "../components/common/FdaNoticeBanner";
import { DuplicateGroupCard } from "../features/duplicates/DuplicateGroupCard";

const DuplicatesSkeleton = () => (
  <div className='space-y-4'>
    {[170, 140, 195].map((w, idx) => {
      const delay = idx * 75;
      return (
        <Card key={idx} variant='default' padding='md' className='space-y-4'>
          <div className='flex items-center justify-between border-b border-surface-border pb-3'>
            <div className='flex items-center gap-3 min-w-0 flex-1'>
              <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
              <div className='min-w-0 flex-1 space-y-2'>
                <Skeleton width={w} height={14} rounded='sm' delayMs={delay + 35} />
                <Skeleton width={135} height={11} rounded='sm' delayMs={delay + 70} />
              </div>
            </div>
            <Skeleton width={88} height={13} rounded='sm' className='shrink-0' delayMs={delay + 55} />
          </div>
          <div className='space-y-2'>
            {[0, 1].map((row) => (
              <div
                key={row}
                className='flex items-center justify-between gap-3 bg-surface-subtle p-2.5 rounded-lg border border-surface-border'
              >
                <Skeleton width={row === 0 ? 280 : 240} height={11} rounded='sm' delayMs={delay + 90 + row * 40} />
                <div className='flex items-center gap-2 shrink-0'>
                  <Skeleton width={20} height={20} rounded='sm' delayMs={delay + 110} />
                  <Skeleton width={row === 0 ? 38 : 64} height={22} rounded='md' delayMs={delay + 130} />
                </div>
              </div>
            ))}
          </div>
        </Card>
      );
    })}
  </div>
);

const EmptyState = ({ message }: { message: string }) => (
  <div className='rounded-xl border border-dashed border-surface-border p-12 flex flex-col items-center justify-center gap-2.5 bg-surface select-none'>
    <AlertCircle className='w-7 h-7 text-text-muted' />
    <p className='text-xs font-medium text-text-secondary text-center'>{message}</p>
  </div>
);

interface DuplicatesPageProps {
  duplicateGroups: DuplicateGroup[];
  targetPath: string | null;
  loading: boolean;
  onRefresh: (targetPath?: string | null) => void;
}

export const DuplicatesPage: React.FC<DuplicatesPageProps> = ({
  duplicateGroups,
  targetPath,
  loading,
  onRefresh,
}) => {
  const queryClient = useQueryClient();
  const [deletingPath, setDeletingPath] = useState<string | null>(null);
  const [bulkModalOpen, setBulkModalOpen] = useState<boolean>(false);
  const [permanentDelete, setPermanentDelete] = useState<boolean>(false);
  const [searchTerm, setSearchTerm] = useState<string>("");

  const removal = useMutation({
    mutationFn: ({ groups, permanent }: { groups: { keeper: string; copies: string[] }[]; permanent: boolean }) =>
      invoke<CleanupResult>("remove_verified_duplicates", { groups, permanent }),
    onSuccess: (result, { permanent }) => {
      setDeletingPath(null);
      setBulkModalOpen(false);
      setPermanentDelete(false);
      showToast({
        message: permanent ? "Duplicate removal finished" : "Move to Trash finished",
        description: `${result.deletedCount} removed. ${result.skippedCount} skipped.`,
        type: result.skippedCount > 0 ? "warning" : "success",
      });
      queryClient.invalidateQueries({ queryKey: ["duplicate-files"] });
      queryClient.invalidateQueries({ queryKey: ["system-drives"] });
    },
    onError: (error) => showToast({ message: "Removal failed", description: String(error), type: "error" }),
  });

  const filteredGroups = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    if (!q) return duplicateGroups;
    return duplicateGroups.filter(
      (g) => g.name.toLowerCase().includes(q) || g.paths.some((p) => p.toLowerCase().includes(q)),
    );
  }, [duplicateGroups, searchTerm]);

  const bulkDuplicatePaths = useMemo(() => {
    return filteredGroups.flatMap((g) => g.paths.slice(1));
  }, [filteredGroups]);

  const totalWaste = filteredGroups.reduce((sum, g) => sum + (g.total_waste || 0), 0);

  const handleChooseFolder = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (selected && typeof selected === "string") {
      onRefresh(selected);
    }
  };

  const handleRevealClick = async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({
        message: "Failed to reveal file",
        description: err?.message || String(err),
        type: "error",
      });
    }
  };

  const handleDeleteClick = (path: string) => {
    setPermanentDelete(false);
    setDeletingPath(path);
  };

  const handleConfirmDelete = () => {
    if (!deletingPath) return;
    const group = duplicateGroups.find((item) => item.paths.slice(1).includes(deletingPath));
    if (group) removal.mutate({ groups: [{ keeper: group.paths[0], copies: [deletingPath] }], permanent: permanentDelete });
  };

  const handleConfirmBulkClean = () => {
    if (bulkDuplicatePaths.length === 0) return;
    removal.mutate({
      groups: filteredGroups.map(({ paths }) => ({ keeper: paths[0], copies: paths.slice(1) })),
      permanent: permanentDelete,
    });
  };

  const handleCancelModal = () => {
    setDeletingPath(null);
    setBulkModalOpen(false);
    setPermanentDelete(false);
  };

  const isDeleting = removal.isPending;

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        <div className='flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-surface-border pb-4'>
          <div>
            <h2 className='text-lg font-semibold text-text-primary'>Duplicate Files</h2>
            <p className='text-xs text-text-secondary mt-0.5'>
              Content-verified identical files — remove extra copies safely to reclaim space.
            </p>
          </div>
          {!loading && filteredGroups.length > 0 && (
            <div className='flex items-center gap-2.5 shrink-0'>
              <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                <span className='text-text-secondary mr-1.5'>Groups:</span>
                <span className='font-semibold text-text-primary font-mono'>{filteredGroups.length}</span>
              </div>
              <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                <span className='text-text-secondary mr-1.5'>Reclaimable:</span>
                <span className='font-semibold text-accent font-mono'>{formatBytes(totalWaste)}</span>
              </div>
              <Button
                variant='outline'
                size='sm'
                onClick={() => {
                  setPermanentDelete(false);
                  setBulkModalOpen(true);
                }}
                leftIcon={<Trash2 className='w-3.5 h-3.5' />}
                className='h-8 text-xs border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
              >
                Trash All Copies ({bulkDuplicatePaths.length})
              </Button>
            </div>
          )}
        </div>

        {/* Scope & Search Bar */}
        <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-border bg-surface p-3.5'>
          <div className='flex items-center gap-2 min-w-0'>
            <span className='text-[11px] font-medium text-text-secondary shrink-0'>Scope:</span>
            <span
              className='text-[11px] font-mono text-text-primary bg-surface-subtle border border-surface-border rounded-md px-2 py-1 truncate max-w-75'
              title={targetPath ?? "Downloads, Documents, Desktop, Pictures, Videos & Music"}
            >
              {targetPath ?? "Default (All User Folders)"}
            </span>
            {targetPath && (
              <Button
                variant='ghost'
                size='sm'
                onClick={() => onRefresh(null)}
                leftIcon={<RotateCcw className='w-3 h-3' />}
                className='h-7 text-[11px]'
              >
                Reset
              </Button>
            )}
          </div>

          <div className='flex items-center gap-2 flex-1 justify-end min-w-60'>
            <Input
              type='text'
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder='Search duplicate groups...'
              leftIcon={<Search className='w-3.5 h-3.5' />}
              surface='subtle'
              containerClassName='flex-1 max-w-xs'
            />

            <Button
              variant='outline'
              size='sm'
              onClick={handleChooseFolder}
              leftIcon={<FolderOpen className='w-3.5 h-3.5' />}
              className='h-8 text-xs shrink-0'
            >
              Choose Folder
            </Button>

            <Button
              variant='outline'
              size='icon-sm'
              onClick={() => onRefresh(targetPath)}
              disabled={loading}
              title='Rescan duplicates'
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </div>

        {!targetPath && <FdaNoticeBanner />}

        {loading ? (
          <DuplicatesSkeleton />
        ) : filteredGroups.length === 0 ? (
          <EmptyState
            message={
              duplicateGroups.length === 0
                ? "No identical duplicate files detected in this scope."
                : "No duplicate groups match your search."
            }
          />
        ) : (
          <div className='space-y-4'>
            {filteredGroups.map((group) => (
              <DuplicateGroupCard
                key={group.paths[0]}
                group={group}
                onDeleteClick={handleDeleteClick}
                onRevealClick={handleRevealClick}
              />
            ))}
          </div>
        )}
      </div>

      <AlertModal
        isOpen={Boolean(deletingPath) || bulkModalOpen}
        title={
          bulkModalOpen
            ? permanentDelete
              ? `Permanently Delete ${bulkDuplicatePaths.length} Duplicates?`
              : `Move ${bulkDuplicatePaths.length} Duplicates to Trash?`
            : permanentDelete
              ? "Permanently Delete Duplicate Copy?"
              : "Move Duplicate Copy to Trash?"
        }
        subtitle={
          bulkModalOpen
            ? `Reclaimable space: ${formatBytes(totalWaste)} (first copy in each group kept)`
            : deletingPath
              ? getPathBasename(deletingPath)
              : ""
        }
        message={
          bulkModalOpen
            ? permanentDelete
              ? "This will permanently delete all extra copies across the listed duplicate groups while keeping one original copy per group."
              : "Extra copies across the listed groups will be moved safely to Trash while keeping one original copy per group."
            : permanentDelete
              ? "This will permanently remove this duplicate copy from disk. Other copies will remain intact."
              : "This duplicate copy will be moved safely to your system Trash. Other copies will remain intact."
        }
        confirmLabel={
          bulkModalOpen
            ? permanentDelete
              ? "Delete All Permanently"
              : "Move All to Trash"
            : permanentDelete
              ? "Delete Permanently"
              : "Move to Trash"
        }
        cancelLabel='Cancel'
        variant={permanentDelete ? "danger" : "warning"}
        isLoading={isDeleting}
        onConfirm={bulkModalOpen ? handleConfirmBulkClean : handleConfirmDelete}
        onCancel={handleCancelModal}
      >
        <Checkbox
          variant='danger'
          checked={permanentDelete}
          onChange={(e) => setPermanentDelete(e.target.checked)}
          label='Permanently delete (skip Trash)'
          className='pt-1'
        />
      </AlertModal>
    </div>
  );
};
