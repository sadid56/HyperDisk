import React, { useState, useMemo } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  FolderOpen,
  RefreshCw,
  Trash2,
  ExternalLink,
  AlertCircle,
  Code2,
  Film,
  HardDrive,
  FileText,
  X,
} from "lucide-react";
import { DevBloatItem, CleanupResult } from "../../types";
import { formatBytes } from "../../utils/formatters";
import { getPathBasename, shortenPath } from "../../utils/pathUtils";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";
import { Checkbox } from "../../components/ui/Checkbox";
import { Skeleton } from "../../components/ui/Skeleton";
import { Tabs } from "../../components/ui/Tabs";
import { AlertModal } from "../../components/ui/AlertModal";
import { showToast } from "../../providers/ToastProvider";

function getKindMeta(kind: string) {
  switch (kind) {
    case "Media Cache":
      return { Icon: Film, color: "text-purple-400" };
    case "App Cache":
      return { Icon: HardDrive, color: "text-accent" };
    case "Temp & Logs":
      return { Icon: FileText, color: "text-amber-400" };
    default:
      return { Icon: Code2, color: "text-accent" };
  }
}

export const DevBloatPanel: React.FC = () => {
  const queryClient = useQueryClient();
  const [targetPath, setTargetPath] = useState<string | null>(null);
  const [kindFilter, setKindFilter] = useState<string>("All");
  const [confirmPaths, setConfirmPaths] = useState<string[] | null>(null);
  const [confirmTitle, setConfirmTitle] = useState<string>("");
  const [permanentDelete, setPermanentDelete] = useState<boolean>(false);

  const bloatQuery = useQuery({
    queryKey: ["dev-bloat", targetPath],
    queryFn: () => invoke<DevBloatItem[]>("fetch_dev_bloat", { targetPath: targetPath ?? null }),
    staleTime: 3 * 60_000,
  });

  const items = useMemo(() => bloatQuery.data ?? [], [bloatQuery.data]);
  const loading = bloatQuery.isPending || bloatQuery.isFetching;

  const cleanMutation = useMutation({
    mutationFn: ({ paths, permanent }: { paths: string[]; permanent: boolean }) =>
      invoke<CleanupResult>("delete_targets_bulk", { paths, permanent }),
    onSuccess: (res, vars) => {
      showToast({
        message: vars.permanent ? "Deleted Permanently" : "Moved to Trash",
        description: `${res.deletedCount} folders removed. ${res.skippedCount} skipped.`,
        type: "success",
      });
      setConfirmPaths(null);
      setPermanentDelete(false);
      queryClient.invalidateQueries({ queryKey: ["dev-bloat", targetPath] });
      queryClient.invalidateQueries({ queryKey: ["system-drives"] });
    },
    onError: (err: any) => {
      showToast({
        message: "Cleanup Failed",
        description: err?.message || String(err),
        type: "error",
      });
    },
  });

  const kinds = useMemo(() => {
    const unique = Array.from(new Set(items.map((i) => i.kind)));
    return ["All", ...unique];
  }, [items]);

  const filteredItems = useMemo(() => {
    if (kindFilter === "All") return items;
    return items.filter((i) => i.kind === kindFilter);
  }, [items, kindFilter]);

  const staleItems = useMemo(() => filteredItems.filter((i) => i.daysOld >= 30), [filteredItems]);
  const totalSize = useMemo(() => filteredItems.reduce((s, i) => s + i.size, 0), [filteredItems]);

  const handleChooseFolder = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (selected && typeof selected === "string") {
      setKindFilter("All");
      setTargetPath(selected);
    }
  };

  const handleReveal = async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({ message: "Reveal Failed", description: err?.message || String(err), type: "error" });
    }
  };

  const handleConfirmClean = () => {
    if (!confirmPaths || confirmPaths.length === 0) return;
    cleanMutation.mutate({ paths: confirmPaths, permanent: permanentDelete });
  };

  return (
    <div className='space-y-4'>
      {/* Simple Single-Row Controls */}
      <div className='flex flex-wrap items-center justify-between gap-2.5'>
        <Tabs
          items={kinds.map((k) => ({ id: k, label: k }))}
          value={kindFilter}
          onChange={setKindFilter}
        />

        <div className='flex items-center gap-2 shrink-0'>
          {!loading && filteredItems.length > 0 && (
            <div className='rounded-lg bg-surface border border-surface-border px-2.5 h-8 flex items-center text-xs'>
              <span className='text-text-secondary mr-1.5'>Total:</span>
              <span className='font-semibold text-accent font-mono'>{formatBytes(totalSize)}</span>
            </div>
          )}

          {!loading && staleItems.length > 0 && (
            <Button
              variant='outline'
              size='sm'
              onClick={() => {
                setPermanentDelete(false);
                setConfirmTitle(`Move ${staleItems.length} Old Folders (30d+) to Trash?`);
                setConfirmPaths(staleItems.map((i) => i.path));
              }}
              leftIcon={<Trash2 className='w-3.5 h-3.5' />}
              className='h-8 text-xs border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
            >
              Trash Old ({formatBytes(staleItems.reduce((s, i) => s + i.size, 0))})
            </Button>
          )}

          {targetPath ? (
            <div className='inline-flex items-center gap-1.5 h-8 px-2.5 rounded-lg bg-accent-soft border border-accent/25 text-xs text-accent'>
              <span className='font-mono truncate max-w-40' title={targetPath}>
                {getPathBasename(targetPath) || targetPath}
              </span>
              <button
                type='button'
                onClick={() => setTargetPath(null)}
                title='Reset to system scan'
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
            onClick={() => queryClient.invalidateQueries({ queryKey: ["dev-bloat", targetPath] })}
            disabled={loading}
            title='Rescan heavy folders'
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          </Button>
        </div>
      </div>

      {loading ? (
        <div className='space-y-2.5'>
          {[180, 150, 210, 140, 170].map((w, idx) => {
            const delay = idx * 65;
            return (
              <Card key={idx} variant='default' padding='sm' className='flex items-center justify-between gap-4'>
                <div className='flex items-center gap-3 min-w-0 flex-1'>
                  <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
                  <div className='min-w-0 flex-1 space-y-2'>
                    <div className='flex items-center gap-2'>
                      <Skeleton width={w} height={14} rounded='sm' delayMs={delay + 40} />
                      <Skeleton width={64} height={16} rounded='sm' delayMs={delay + 80} />
                      <Skeleton width={40} height={12} rounded='sm' delayMs={delay + 100} />
                    </div>
                    <Skeleton width={w + 110} height={10} rounded='sm' delayMs={delay + 120} />
                  </div>
                </div>
                <div className='flex items-center gap-2.5 shrink-0'>
                  <Skeleton width={64} height={14} rounded='sm' delayMs={delay + 60} />
                  <Skeleton width={32} height={32} rounded='lg' delayMs={delay + 90} />
                  <Skeleton width={70} height={32} rounded='lg' delayMs={delay + 120} />
                </div>
              </Card>
            );
          })}
        </div>
      ) : filteredItems.length === 0 ? (
        <div className='rounded-xl border border-dashed border-surface-border p-12 flex flex-col items-center justify-center gap-2.5 bg-surface'>
          <AlertCircle className='w-7 h-7 text-text-muted' />
          <p className='text-xs font-medium text-text-secondary text-center'>
            No heavy caches or regenerable folders found in this scope.
          </p>
        </div>
      ) : (
        <div className='space-y-2.5'>
          {filteredItems.map((item) => {
            const { Icon, color } = getKindMeta(item.kind);
            return (
              <Card
                key={item.path}
                variant='default'
                padding='sm'
                className='flex items-center justify-between gap-4 hover:border-border-strong transition-colors'
              >
                <div className='flex items-center gap-3 min-w-0'>
                  <div className={`w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center shrink-0 ${color}`}>
                    <Icon className='w-4.5 h-4.5' />
                  </div>
                  <div className='min-w-0'>
                    <div className='flex items-center gap-2'>
                      <h4 className='text-sm font-semibold text-text-primary truncate'>
                        {item.projectName} · {item.name}
                      </h4>
                      <span className='px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-[9px] font-bold text-text-secondary uppercase font-mono shrink-0'>
                        {item.kind}
                      </span>
                      <span
                        className={`text-[10px] font-mono shrink-0 ${
                          item.daysOld >= 30 ? "text-warning font-semibold" : "text-text-muted"
                        }`}
                      >
                        {item.daysOld === 0 ? "Today" : `${item.daysOld}d old`}
                      </span>
                    </div>
                    <p className='text-[11px] text-text-muted font-mono truncate mt-0.5' title={item.path}>
                      {shortenPath(item.path)}
                    </p>
                  </div>
                </div>

                <div className='flex items-center gap-2.5 shrink-0'>
                  <span className='text-sm font-semibold text-text-primary font-mono min-w-20 text-right'>
                    {formatBytes(item.size)}
                  </span>
                  <Button
                    variant='outline'
                    size='icon-sm'
                    onClick={() => handleReveal(item.path)}
                    title='Show in Finder / File Manager'
                  >
                    <ExternalLink className='w-3.5 h-3.5' />
                  </Button>
                  <Button
                    variant='outline'
                    size='sm'
                    onClick={() => {
                      setPermanentDelete(false);
                      setConfirmTitle(`Move ${item.projectName} · ${item.name} to Trash?`);
                      setConfirmPaths([item.path]);
                    }}
                    leftIcon={<Trash2 className='w-3.5 h-3.5' />}
                    className='h-8 text-xs border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
                  >
                    Trash
                  </Button>
                </div>
              </Card>
            );
          })}
        </div>
      )}

      <AlertModal
        isOpen={Boolean(confirmPaths)}
        title={confirmTitle}
        subtitle={
          confirmPaths ? `${confirmPaths.length} ${confirmPaths.length === 1 ? "folder" : "folders"}` : ""
        }
        message='These cached or build folders are automatically recreated by their apps or tools when needed.'
        confirmLabel={permanentDelete ? "Delete Permanently" : "Move to Trash"}
        cancelLabel='Cancel'
        variant={permanentDelete ? "danger" : "warning"}
        isLoading={cleanMutation.isPending}
        onConfirm={handleConfirmClean}
        onCancel={() => {
          setConfirmPaths(null);
          setPermanentDelete(false);
        }}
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
