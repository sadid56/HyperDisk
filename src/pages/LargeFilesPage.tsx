import React, { useState, useMemo } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, FolderOpen, RefreshCw, Search, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { formatBytes } from "../utils/formatters";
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
  <div className='space-y-3'>
    {[175, 145, 200, 160, 130].map((w, idx) => {
      const delay = idx * 65;
      return (
        <Card key={idx} variant='default' padding='sm' className='flex items-center justify-between gap-4'>
          <div className='flex items-center gap-3 min-w-0 flex-1'>
            <Skeleton width={40} height={40} rounded='lg' className='shrink-0' delayMs={delay} />
            <div className='min-w-0 flex-1 space-y-2'>
              <div className='flex items-center gap-2'>
                <Skeleton width={w} height={14} rounded='sm' delayMs={delay + 40} />
                <Skeleton width={52} height={16} rounded='sm' delayMs={delay + 80} />
              </div>
              <Skeleton width={w + 90} height={11} rounded='sm' delayMs={delay + 120} />
            </div>
          </div>
          <div className='flex items-center gap-2.5 shrink-0'>
            <Skeleton width={68} height={14} rounded='sm' delayMs={delay + 60} />
            <Skeleton width={32} height={32} rounded='lg' delayMs={delay + 90} />
            <Skeleton width={70} height={32} rounded='lg' delayMs={delay + 120} />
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
    deleteMutation.mutate({ target: deletingPath, permanent: permanentDelete });
  };

  const handleCancelDelete = () => {
    setDeletingPath(null);
    setPermanentDelete(false);
  };

  const totalSize = filteredFiles.reduce((sum, f) => sum + (f.size || 0), 0);

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        <div className='flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-surface-border pb-4'>
          <div>
            <h2 className='text-lg font-semibold text-text-primary'>Large Files</h2>
            <p className='text-xs text-text-secondary mt-0.5'>
              Quickly find heavy downloads, videos, and installers you can safely move to Trash.
            </p>
          </div>
          {!loading && filteredFiles.length > 0 && (
            <div className='flex items-center gap-3 shrink-0'>
              <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                <span className='text-text-secondary mr-1.5'>Files:</span>
                <span className='font-semibold text-text-primary font-mono'>{filteredFiles.length}</span>
              </div>
              <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                <span className='text-text-secondary mr-1.5'>Total:</span>
                <span className='font-semibold text-accent font-mono'>{formatBytes(totalSize)}</span>
              </div>
            </div>
          )}
        </div>

        {/* Simple Single-Row Controls */}
        <div className='flex flex-wrap items-center justify-between gap-2.5'>
          <div className='flex items-center gap-2 flex-1 min-w-52'>
            <Input
              type='text'
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder='Search large files...'
              leftIcon={<Search className='w-3.5 h-3.5' />}
              containerClassName='flex-1 max-w-64'
            />

            <Tabs
              items={FILTER_GROUPS}
              value={selectedGroup}
              onChange={setSelectedGroup}
            />
          </div>

          <div className='flex items-center gap-2 shrink-0'>
            {targetPath ? (
              <div className='inline-flex items-center gap-1.5 h-8 px-2.5 rounded-lg bg-accent-soft border border-accent/25 text-xs text-accent'>
                <span className='font-mono truncate max-w-40' title={targetPath}>
                  {getPathBasename(targetPath) || targetPath}
                </span>
                <button
                  type='button'
                  onClick={() => onRefresh(null, minSizeMb)}
                  title='Reset to default folders'
                  className='hover:text-text-primary cursor-pointer'
                >
                  <X className='w-3.5 h-3.5' />
                </button>
              </div>
            ) : (
              <Button
                variant='outline'
                size='sm'
                onClick={handleChooseFolder}
                leftIcon={<FolderOpen className='w-3.5 h-3.5' />}
                className='h-8 text-xs'
              >
                Folder
              </Button>
            )}

            <Button
              variant='outline'
              size='icon-sm'
              onClick={() => onRefresh(targetPath, minSizeMb)}
              disabled={loading}
              title='Rescan large files'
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
          <div className='space-y-3'>
            {filteredFiles.map((file) => (
              <LargeFileCard
                key={file.path}
                file={file}
                onDeleteClick={handleDeleteClick}
                onRevealClick={handleRevealClick}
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
