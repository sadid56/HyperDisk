import React, { useState, useMemo, useCallback } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, FolderOpen, RefreshCw, RotateCcw, Search } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { getPathBasename } from "../utils/pathUtils";
import { LargeFile } from "../types";
import { invoke } from "@tauri-apps/api/core";
import { showToast } from "../providers/ToastProvider";
import { AlertModal } from "../components/ui/AlertModal";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Checkbox } from "../components/ui/Checkbox";
import { Input } from "../components/ui/Input";
import { Skeleton } from "../components/ui/Skeleton";
import { Tabs } from "../components/ui/Tabs";
import { FdaNoticeBanner } from "../components/common/FdaNoticeBanner";
import { LargeFileCard } from "../features/largefiles/LargeFileCard";

const LargeFilesSkeleton = () => (
  <div className='space-y-2.5'>
    {[175, 145, 200, 160, 130].map((w, idx) => {
      const delay = idx * 65;
      return (
        <Card key={idx} variant='default' padding='none' className='p-3.5'>
          <div className='flex items-center justify-between gap-4'>
            <div className='flex items-center gap-3 min-w-0 flex-1'>
              <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
              <div className='min-w-0 flex-1 space-y-2'>
                <div className='flex items-center gap-2'>
                  <Skeleton width={w} height={14} rounded='sm' delayMs={delay + 35} />
                  <Skeleton width={48} height={16} rounded='sm' delayMs={delay + 65} />
                </div>
                <Skeleton width={w + 90} height={11} rounded='sm' delayMs={delay + 95} />
              </div>
            </div>
            <div className='flex items-center gap-2.5 shrink-0'>
              <Skeleton width={64} height={14} rounded='sm' delayMs={delay + 55} />
              <Skeleton width={28} height={28} rounded='md' delayMs={delay + 85} />
              <Skeleton width={28} height={28} rounded='md' delayMs={delay + 110} />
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

interface LargeFilesPageProps {
  largeFiles: LargeFile[];
  targetPath: string | null;
  minSizeMb: number;
  loading: boolean;
  onRefresh: (targetPath?: string | null, minSizeMb?: number) => void;
}

const FILTER_GROUPS = [
  { id: "All", label: "All" },
  { id: "Video", label: "Videos" },
  { id: "Installer", label: "Installers" },
  { id: "Archive", label: "Archives" },
  { id: "Other", label: "Other" },
] as const;

export const LargeFilesPage: React.FC<LargeFilesPageProps> = ({
  largeFiles,
  targetPath,
  minSizeMb,
  loading,
  onRefresh,
}) => {
  const queryClient = useQueryClient();
  const [deletingPath, setDeletingPath] = useState<string | null>(null);
  const [permanentDelete, setPermanentDelete] = useState<boolean>(false);
  const [searchTerm, setSearchTerm] = useState<string>("");
  const [selectedGroup, setSelectedGroup] = useState<string>("All");

  const deleteMutation = useMutation({
    mutationFn: ({ target, permanent }: { target: string; permanent: boolean }) =>
      invoke(permanent ? "delete_item_permanently" : "delete_target_item", { targetPath: target }),
    onSuccess: (_res, vars) => {
      setDeletingPath(null);
      setPermanentDelete(false);
      showToast({
        message: vars.permanent ? "File Deleted Permanently" : "Moved to Trash",
        description: vars.permanent
          ? "The file was permanently removed from your disk."
          : "The file was moved safely to your system Trash.",
        type: "success",
      });
      queryClient.invalidateQueries({ queryKey: ["large-files"] });
      queryClient.invalidateQueries({ queryKey: ["system-drives"] });
    },
    onError: (err: any) => {
      showToast({
        message: "Delete Failed",
        description: err?.message || String(err),
        type: "error",
      });
    },
  });

  const filteredFiles = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    return largeFiles.filter((f) => {
      if (selectedGroup === "Other") {
        if (f.file_type === "Video" || f.file_type === "Installer" || f.file_type === "Archive") return false;
      } else if (selectedGroup !== "All" && f.file_type !== selectedGroup) {
        return false;
      }
      if (q && !f.name.toLowerCase().includes(q) && !f.path.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [largeFiles, searchTerm, selectedGroup]);

  const handleChooseFolder = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (selected && typeof selected === "string") {
      onRefresh(selected, minSizeMb);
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
    deleteMutation.mutate({ target: deletingPath, permanent: permanentDelete });
  };

  const handleCancelDelete = () => {
    setDeletingPath(null);
    setPermanentDelete(false);
  };

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        {/* Search + Filters Toolbar */}
        <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-border bg-surface p-3.5'>
          <Input
            type='text'
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            placeholder='Search large files...'
            leftIcon={<Search className='w-3.5 h-3.5' />}
            surface='subtle'
            containerClassName='flex-1 min-w-56 max-w-xs'
          />

          <div className='flex items-center gap-2 flex-wrap'>
            <Tabs
              items={FILTER_GROUPS}
              value={selectedGroup}
              onChange={setSelectedGroup}
              surface='subtle'
            />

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
                onClick={() => onRefresh(null, minSizeMb)}
                title='Reset to default folders'
                aria-label='Reset to default folders'
              >
                <RotateCcw className='w-3.5 h-3.5' />
              </Button>
            )}

            <Button
              variant='outline'
              size='icon-sm'
              onClick={() => onRefresh(targetPath, minSizeMb)}
              disabled={loading}
              title='Rescan large files'
              aria-label='Rescan large files'
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </div>

        {!targetPath && <FdaNoticeBanner />}

        {loading ? (
          <LargeFilesSkeleton />
        ) : filteredFiles.length === 0 ? (
          <EmptyState
            message={
              largeFiles.length === 0
                ? `No files larger than ${minSizeMb >= 1000 ? `${minSizeMb / 1000} GB` : `${minSizeMb} MB`} found.`
                : "No files match your search or selected category."
            }
          />
        ) : (
          <div className='space-y-2.5'>
            {filteredFiles.map((file) => (
              <LargeFileCard
                key={file.path}
                file={file}
                onDeleteClick={handleDeleteClick}
                onRevealClick={handleRevealClick}
                onCopyPath={handleCopyPath}
              />
            ))}
          </div>
        )}
      </div>

      <AlertModal
        isOpen={Boolean(deletingPath)}
        title={permanentDelete ? "Permanently Delete File?" : "Move File to Trash?"}
        subtitle={deletingPath ? getPathBasename(deletingPath) : ""}
        message={
          permanentDelete
            ? "This will permanently remove this file from disk. This action cannot be undone."
            : "This file will be moved safely to your system Trash and can be restored anytime."
        }
        confirmLabel={permanentDelete ? "Delete Permanently" : "Move to Trash"}
        cancelLabel='Cancel'
        variant={permanentDelete ? "danger" : "warning"}
        isLoading={deleteMutation.isPending}
        onConfirm={handleConfirmDelete}
        onCancel={handleCancelDelete}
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
