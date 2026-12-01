import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { ShieldAlert, AlertTriangle } from "lucide-react";
import { AlertModal } from "../../components/ui/AlertModal";
import { Checkbox } from "../../components/ui/Checkbox";
import type { InstalledApp, CleanupResult, RemoveSafetyReport } from "../../types";
import { formatBytes } from "../../utils/formatters";
import { showToast } from "../../providers/ToastProvider";

export interface UninstallModalState {
  app: InstalledApp;
  mode: "full" | "data-only";
}

export function AppRemovalDialog({ modalState, onClose }: { modalState: UninstallModalState; onClose: () => void }) {
  const [permanentDelete, setPermanentDelete] = useState(false);
  const queryClient = useQueryClient();
  const removeMutation = useMutation({
    mutationFn: ({ paths, permanent }: { paths: string[]; permanent: boolean }) =>
      invoke<CleanupResult>("remove_app_items", { paths, permanent, appName: modalState.app.name, bundleId: modalState.app.bundleId }),
    onSuccess: (res, vars) => {
      showToast({
        message: vars.permanent ? "Removed Permanently" : "Moved to Trash",
        description: `${res.deletedCount} removed. ${res.skippedCount} skipped.`,
        type: "success",
      });
      onClose();
      queryClient.invalidateQueries({ queryKey: ["installed-apps"] });
      queryClient.invalidateQueries({ queryKey: ["system-drives"] });
    },
    onError: (err: any) => {
      showToast({
        message: "Removal Failed",
        description: err?.message || String(err),
        type: "error",
      });
    },
  });

  const modalTargets = useMemo(() => {

    const { app, mode } = modalState;
    const leftoverPaths = app.leftovers.map((l) => l.path);
    if (app.isOrphan || mode === "data-only") {
      return Array.from(new Set(leftoverPaths));
    }
    return Array.from(new Set([app.path, ...leftoverPaths]));
  }, [modalState]);

  const modalBytes = useMemo(() => {
    if (modalState.app.isOrphan || modalState.mode === "data-only") {
      return modalState.app.leftoverSize;
    }
    return modalState.app.appSize + modalState.app.leftoverSize;
  }, [modalState]);

  const safetyQuery = useQuery({
    queryKey: ["app-remove-safety", modalState?.app.path, modalTargets, modalState?.mode],
    queryFn: () =>
      invoke<RemoveSafetyReport>("check_app_remove_safety", {
        paths: modalTargets,
        appName: modalState.app.name,
        bundleId: modalState.app.bundleId,
      }),
    enabled: Boolean(modalState && modalTargets.length > 0),
    staleTime: 0,
  });

  const safetyReport = safetyQuery.data;

  const canRemove = safetyQuery.isSuccess && !safetyQuery.isFetching && safetyReport?.blocked === false;

  const handleConfirmUninstall = () => {
    if (!modalState || modalTargets.length === 0 || !canRemove) return;
    removeMutation.mutate({ paths: modalTargets, permanent: permanentDelete });
  };

  return (
      <AlertModal
        isOpen={Boolean(modalState)}
        title={
          modalState?.app.isOrphan
            ? permanentDelete
              ? "Permanently Delete Orphan Data?"
              : "Move Orphan Data to Trash?"
            : modalState?.mode === "data-only"
              ? permanentDelete
                ? `Permanently Delete ${modalState.app.name} Data?`
                : `Move ${modalState?.app.name} Data to Trash?`
              : permanentDelete
                ? `Permanently remove files for ${modalState?.app.name}?`
                : `Move ${modalState?.app.name} to Trash?`
        }
        subtitle={`${modalTargets.length} ${modalTargets.length === 1 ? "item" : "items"} · ${formatBytes(modalBytes)}`}
        message={
          modalState?.mode === "data-only"
            ? "Removes cached/support folders while keeping the application installed."
            : modalState?.app.isOrphan
              ? "Removes orphaned application data left behind on disk."
              : "Removes the listed app files or launcher and its associated data. A package-managed installation may remain."
        }
        confirmLabel={permanentDelete ? "Delete Permanently" : "Move to Trash"}
        cancelLabel={safetyReport?.blocked ? "Close" : "Cancel"}
        variant={safetyReport?.blocked || permanentDelete ? "danger" : "warning"}
        isLoading={removeMutation.isPending || safetyQuery.isPending}
        confirmDisabled={!canRemove}
        onConfirm={handleConfirmUninstall}
        onCancel={onClose}
      >
        {safetyQuery.isPending ? (
          <div className='p-2.5 rounded-lg bg-surface-subtle border border-surface-border text-xs text-text-secondary'>
            Checking running processes & system dependencies...
          </div>
        ) : safetyQuery.isError ? (
          <p role="alert">Could not verify removal safety. Close and retry.</p>
        ) : safetyReport?.blocked ? (
          <div className='p-3 rounded-lg bg-danger/10 border border-danger/30 text-xs text-danger space-y-1.5'>
            <div className='font-semibold flex items-center gap-1.5'>
              <ShieldAlert className='w-4 h-4 shrink-0' />
              <span>Removal Stopped — Dependency / Active Process Detected</span>
            </div>
            <ul className='list-disc pl-5 space-y-0.5 text-[11px]'>
              {safetyReport.blockReasons.map((reason, idx) => (
                <li key={idx}>{reason}</li>
              ))}
            </ul>
          </div>
        ) : (
          <div className='space-y-2.5'>
            {((safetyReport?.warnings && safetyReport.warnings.length > 0) ||
              (modalState && modalState.app.safety !== "safe")) && (
              <div className='p-2.5 rounded-lg bg-warning/10 border border-warning/25 text-xs text-warning space-y-1'>
                <div className='font-semibold flex items-center gap-1.5 text-[11px]'>
                  <AlertTriangle className='w-3.5 h-3.5 shrink-0' />
                  <span>Safety Notice</span>
                </div>
                <ul className='list-disc pl-4 space-y-0.5 text-[11px]'>
                  {modalState?.app.safety !== "safe" && <li>{modalState?.app.safetyReason}</li>}
                  {safetyReport?.warnings.map((w, idx) => (
                    <li key={idx}>{w}</li>
                  ))}
                </ul>
              </div>
            )}

            <Checkbox
              variant='danger'
              checked={permanentDelete}
              onChange={(e) => setPermanentDelete(e.target.checked)}
              label='Permanently delete (skip Trash)'
              className='pt-1'
            />
          </div>
        )}
      </AlertModal>
  );
}
