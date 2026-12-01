import React, { useCallback } from "react";
import { HardDrive, Usb, ArrowRight } from "lucide-react";
import { formatBytes } from "../utils/formatters";
import { SystemDrive, FileNode } from "../types";

interface VolumesPageProps {
  drives: SystemDrive[];
  isScanning: boolean;
  onScanPath: (path: string) => void;
  flatNodes?: FileNode[];
}

interface VolumeRowProps {
  drive: SystemDrive;
  isScanning: boolean;
  onScanPath: (path: string) => void;
}

const VolumeRow = React.memo<VolumeRowProps>(({ drive, isScanning, onScanPath }) => {
  const total = Math.max(0, drive.total_space);
  const available = Math.max(0, drive.available_space);
  const used = total >= available ? total - available : 0;
  const clampedPct = total > 0 ? Math.min(100, Math.max(0, (used / total) * 100)) : 0;

  const browseable = Boolean(drive.mount_point);
  const interactive = browseable && !isScanning;

  const handleClick = useCallback(() => {
    if (interactive) onScanPath(drive.mount_point);
  }, [interactive, onScanPath, drive.mount_point]);

  const Icon = drive.is_removable ? Usb : HardDrive;
  const barColor =
    clampedPct >= 90 ? "bg-danger" : clampedPct >= 75 ? "bg-warning" : "bg-accent-emphasis";

  return (
    <button
      type='button'
      disabled={!interactive}
      onClick={handleClick}
      className={`group text-left rounded-xl border border-surface-border bg-surface p-5 flex flex-col gap-4 transition-colors duration-200 w-full ${
        interactive
          ? "cursor-pointer hover:border-border-strong hover:bg-surface-hover"
          : "opacity-60 cursor-not-allowed"
      }`}
    >
      <div className='flex items-center justify-between gap-4 w-full'>
        <div className='flex items-center gap-3 min-w-0'>
          <div className='w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center text-accent shrink-0'>
            <Icon className='w-4 h-4' />
          </div>
          <div className='min-w-0'>
            <div className='flex items-center gap-2 flex-wrap'>
              <h4 className='text-sm font-semibold text-text-primary truncate'>
                {drive.name || drive.mount_point}
              </h4>
              {drive.file_system && (
                <span className='text-[10px] font-mono font-medium uppercase px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-text-secondary'>
                  {drive.file_system}
                </span>
              )}
              {drive.is_removable && (
                <span className='text-[10px] font-mono font-medium uppercase px-1.5 py-0.5 rounded bg-warning/10 border border-warning/20 text-warning'>
                  Removable
                </span>
              )}
              {drive.is_read_only && (
                <span className='text-[10px] font-mono font-medium uppercase px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-text-muted'>
                  Read-Only
                </span>
              )}
            </div>
            <p className='text-[11px] text-text-muted font-mono truncate mt-0.5'>
              {drive.mount_point || "Unmounted"}
              {drive.smart_status && drive.smart_status !== "Unknown" ? ` · SMART: ${drive.smart_status}` : ""}
            </p>
          </div>
        </div>

        <div className='flex items-center gap-1.5 text-xs font-medium text-text-secondary group-hover:text-text-primary shrink-0'>
          <span className='hidden sm:inline'>Scan</span>
          <ArrowRight className='w-3.5 h-3.5 text-text-muted group-hover:text-text-primary group-hover:translate-x-0.5 transition-all' />
        </div>
      </div>

      <div className='h-2 w-full bg-track rounded-full overflow-hidden flex'>
        <div
          className={`h-full rounded-full transition-all duration-500 ${barColor}`}
          style={{ width: `${clampedPct}%` }}
        />
      </div>

      <div className='grid grid-cols-2 sm:grid-cols-4 gap-3 w-full'>
        <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2'>
          <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Total</span>
          <span className='text-xs font-semibold text-text-primary font-mono mt-0.5 block'>
            {total > 0 ? formatBytes(total) : "—"}
          </span>
        </div>
        <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2'>
          <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Used</span>
          <span className='text-xs font-semibold text-text-primary font-mono mt-0.5 block'>
            {total > 0 ? formatBytes(used) : "—"}
          </span>
        </div>
        <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2'>
          <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Available</span>
          <span className='text-xs font-semibold text-accent font-mono mt-0.5 block'>
            {total > 0 ? formatBytes(available) : "—"}
          </span>
        </div>
        <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2'>
          <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Usage</span>
          <span className='text-xs font-semibold text-text-primary font-mono mt-0.5 block'>
            {total > 0 ? `${clampedPct.toFixed(1)}%` : "—"}
          </span>
        </div>
      </div>
    </button>
  );
});

VolumeRow.displayName = "VolumeRow";

export const VolumesPage: React.FC<VolumesPageProps> = React.memo(
  ({ drives, isScanning, onScanPath }) => {
    return (
      <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
        <div className='max-w-5xl mx-auto space-y-6'>
          <div className='flex items-center justify-between border-b border-surface-border pb-4'>
            <div>
              <h2 className='text-lg font-semibold text-text-primary'>Local Volumes</h2>
              <p className='text-xs text-text-secondary mt-0.5'>
                Select a local storage volume or removable disk to scan storage distribution.
              </p>
            </div>
          </div>

          <div className='grid grid-cols-1 gap-4'>
            {drives.length === 0 ? (
              <div className='rounded-xl border border-dashed border-surface-border p-12 flex flex-col items-center justify-center gap-3 bg-surface'>
                <HardDrive className='w-8 h-8 text-text-muted animate-pulse' />
                <p className='text-xs font-medium text-text-secondary'>
                  No mounted storage volumes found.
                </p>
              </div>
            ) : (
              drives.map((drive, idx) => (
                <VolumeRow
                  key={drive.mount_point || `${drive.name ?? "vol"}-${idx}`}
                  drive={drive}
                  isScanning={isScanning}
                  onScanPath={onScanPath}
                />
              ))
            )}
          </div>
        </div>
      </div>
    );
  },
);

VolumesPage.displayName = "VolumesPage";
