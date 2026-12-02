import React, { useState, useMemo, useCallback } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  ChevronsDownUp,
  ChevronsUpDown,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Search,
  Trash2,
} from "lucide-react";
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
  <div className='space-y-2.5'>
    {[175, 145, 200, 160, 185].map((w, idx) => {
      const delay = idx * 65;
      return (
        <Card key={idx} variant='default' padding='none' className='p-3.5'>
          <div className='flex items-center justify-between gap-4'>
            <div className='flex items-center gap-3 min-w-0 flex-1'>
              <Skeleton width={16} height={16} rounded='sm' className='shrink-0' delayMs={delay} />
              <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
              <div className='min-w-0 flex-1 space-y-2'>
                <Skeleton width={w} height={14} rounded='sm' delayMs={delay + 30} />
                <Skeleton width={220} height={11} rounded='sm' delayMs={delay + 60} />
              </div>
            </div>
            <div className='text-right space-y-1.5 shrink-0'>
              <Skeleton width={64} height={14} rounded='sm' delayMs={delay + 45} />
              <Skeleton width={40} height={10} rounded='sm' className='ml-auto' delayMs={delay + 70} />
            </div>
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
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>({});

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

  const allExpanded =
    filteredGroups.length > 0 && filteredGroups.every((g) => Boolean(expandedGroups[g.paths[0]]));

  const toggleExpand = useCallback((key: string) => {
    setExpandedGroups((prev) => (prev[key] ? {} : { [key]: true }));
  }, []);

  const toggleExpandAll = useCallback(() => {
    if (allExpanded) {
      setExpandedGroups({});
    } else {
      const next: Record<string, boolean> = {};
      for (const group of filteredGroups) {
        next[group.paths[0]] = true;
      }
      setExpandedGroups(next);
    }
  }, [allExpanded, filteredGroups]);

  const handleChooseFolder = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (selected && typeof selected === "string") {
      onRefresh(selected);
    }
  };

  const handleRevealClick = useCallback(async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({
        message: "Failed to reveal file",
        description: err?.message || String(err),
        type: "error",
      });
    }
  }, []);

  const handleCopyPath = useCallback((path: string) => {
    navigator.clipboard.writeText(path);
    showToast({ message: "Copied", description: path, type: "success" });
  }, []);

  const handleDeleteClick = useCallback((path: string) => {
    setPermanentDelete(false);
    setDeletingPath(path);
  }, []);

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
        {/* Search + Actions Toolbar */}
        <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-border bg-surface p-3.5'>
          <Input
            type='text'
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            placeholder='Search duplicate groups...'
            leftIcon={<Search className='w-3.5 h-3.5' />}
            surface='subtle'
            containerClassName='flex-1 min-w-56 max-w-xs'
          />

          <div className='flex items-center gap-2'>
            {!loading && bulkDuplicatePaths.length > 0 && (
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
            )}

            {filteredGroups.length > 0 && !loading && (
              <Button
                variant='outline'
                size='sm'
                onClick={toggleExpandAll}
                leftIcon={
                  allExpanded ? <ChevronsDownUp className='w-3.5 h-3.5' /> : <ChevronsUpDown className='w-3.5 h-3.5' />
                }
                title={allExpanded ? "Collapse all groups" : "Expand all duplicate paths"}
                className='h-8 text-xs'
              >
                {allExpanded ? "Collapse All" : "Expand All"}
              </Button>
            )}

            <Button
              variant='outline'
              size='icon-sm'
              onClick={handleChooseFolder}
              title={targetPath ? `Scan folder (${targetPath})` : "Choose folder to scan"}
              aria-label='Choose folder to scan'
            >
              <FolderOpen className='w-3.5 h-3.5' />
            </Button>

            {targetPath && (
              <Button
                variant='outline'
                size='icon-sm'
                onClick={() => onRefresh(null)}
                title='Reset to default folders'
                aria-label='Reset to default folders'
              >
                <RotateCcw className='w-3.5 h-3.5' />
              </Button>
            )}

            <Button
              variant='outline'
              size='icon-sm'
              onClick={() => onRefresh(targetPath)}
              disabled={loading}
              title='Rescan duplicates'
              aria-label='Rescan duplicates'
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
                ? "No identical duplicate files detected."
                : "No duplicate groups match your search."
            }
          />
        ) : (
          <div className='space-y-2.5'>
            {filteredGroups.map((group) => {
              const key = group.paths[0];
              return (
                <DuplicateGroupCard
                  key={key}
                  group={group}
                  isExpanded={Boolean(expandedGroups[key])}
                  onToggleExpand={toggleExpand}
                  onDeleteClick={handleDeleteClick}
                  onRevealClick={handleRevealClick}
                  onCopyPath={handleCopyPath}
                />
              );
            })}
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
