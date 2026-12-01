import React, { useState, useEffect, useRef, useMemo, useCallback } from "react";
import { listen } from "@tauri-apps/api/event";
import { formatBytes } from "../../utils/formatters";
import { SystemDrive } from "../../types";
import { Skeleton } from "../../components/ui/Skeleton";
import { UploadCloud } from "lucide-react";

interface VolumeDetailsCardProps {
  systemDrive: SystemDrive;
  isLoading?: boolean;
  onScanPath: (path: string) => void;
}

interface DragDropPayload {
  paths?: string[];
}

const CIRCLE_RADIUS = 44;
const CIRCUMFERENCE = 2 * Math.PI * CIRCLE_RADIUS;

export const VolumeDetailsCard: React.FC<VolumeDetailsCardProps> = React.memo(({ systemDrive, isLoading, onScanPath }) => {
  const [isDragging, setIsDragging] = useState(false);
  const isDraggingRef = useRef(false);
  const onScanPathRef = useRef(onScanPath);

  useEffect(() => {
    onScanPathRef.current = onScanPath;
  }, [onScanPath]);

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const register = async (event: string, handler: (payload: unknown) => void) => {
      try {
        const unlisten = await listen(event, (e) => {
          if (!disposed) handler(e.payload);
        });
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      } catch {
        void 0;
      }
    };

    const setDragging = (value: boolean) => {
      if (isDraggingRef.current === value) return;
      isDraggingRef.current = value;
      setIsDragging(value);
    };

    void register("tauri://drag-over", () => setDragging(true));
    void register("tauri://drag-leave", () => setDragging(false));
    void register("tauri://drag-drop", (payload) => {
      setDragging(false);
      const paths = (payload as DragDropPayload | null)?.paths;
      if (paths && paths.length > 0) onScanPathRef.current(paths[0]);
    });

    return () => {
      disposed = true;
      for (const u of unlisteners) u();
      unlisteners.length = 0;
    };
  }, []);

  const { total, available, used, usedPercent } = useMemo(() => {
    const t = Math.max(0, systemDrive.total_space);
    const a = Math.max(0, systemDrive.available_space);
    const u = t >= a ? t - a : 0;
    const p = t > 0 ? Math.min(100, Math.max(0, (u / t) * 100)) : 0;
    return { total: t, available: a, used: u, usedPercent: p };
  }, [systemDrive.total_space, systemDrive.available_space]);

  const totalStr = total > 0 ? formatBytes(total) : "—";
  const usedStr = total > 0 ? formatBytes(used) : "—";
  const availableStr = total > 0 ? formatBytes(available) : "—";

  const strokeDashoffset = CIRCUMFERENCE - (CIRCUMFERENCE * usedPercent) / 100;

  const ringStroke =
    usedPercent >= 90 ? "var(--danger-color)" : usedPercent >= 75 ? "var(--warning-color)" : "var(--accent-emphasis-color)";

  const handleCircleClick = useCallback(() => {
    onScanPathRef.current(systemDrive.mount_point);
  }, [systemDrive.mount_point]);

  if (isLoading) {
    return (
      <div className='rounded-xl border border-surface-border/60 bg-surface/40 p-5 flex flex-col md:flex-row items-center gap-6 select-none'>
        <div className='w-36 h-36 flex items-center justify-center shrink-0'>
          <Skeleton width={132} height={132} rounded='full' />
        </div>
        <div className='flex-1 space-y-4 w-full'>
          <div className='space-y-2'>
            <Skeleton width={180} height={16} rounded='sm' />
            <Skeleton width={260} height={10} rounded='sm' />
          </div>
          <div className='grid grid-cols-2 sm:grid-cols-4 gap-3'>
            <Skeleton height={44} rounded='md' />
            <Skeleton height={44} rounded='md' />
            <Skeleton height={44} rounded='md' />
            <Skeleton height={44} rounded='md' />
          </div>
        </div>
      </div>
    );
  }

  return (
    <div
      className={`rounded-xl border p-5 flex flex-col md:flex-row items-center gap-6 select-none transition-colors duration-200 ${
        isDragging ? "border-accent bg-accent-soft" : "border-surface-border bg-surface"
      }`}
    >
      <div
        onClick={handleCircleClick}
        className={`relative w-36 h-36 rounded-full flex flex-col items-center justify-center cursor-pointer transition-colors duration-200 shrink-0 group/circle overflow-hidden ${
          isDragging ? "bg-accent-soft border border-accent" : "bg-surface-subtle border border-surface-border hover:border-border-strong"
        }`}
      >
        <svg viewBox='0 0 100 100' className='absolute inset-0 w-full h-full transform -rotate-90 pointer-events-none'>
          <circle cx='50' cy='50' r={CIRCLE_RADIUS} fill='transparent' stroke='var(--track-color)' strokeWidth='5' />
          <circle
            cx='50'
            cy='50'
            r={CIRCLE_RADIUS}
            fill='transparent'
            stroke={ringStroke}
            strokeWidth='5'
            strokeLinecap='round'
            strokeDasharray={CIRCUMFERENCE}
            strokeDashoffset={strokeDashoffset}
            className='transition-all duration-700 ease-out'
          />
        </svg>

        <div
          className={`flex flex-col items-center justify-center text-center px-3 relative z-10 transition-opacity duration-200 ${
            !isDragging ? "group-hover/circle:opacity-0" : ""
          }`}
        >
          {isDragging ? (
            <>
              <UploadCloud className='w-6 h-6 text-accent' />
              <span className='text-[10px] font-semibold text-accent uppercase tracking-wider mt-1'>Drop to Scan</span>
            </>
          ) : (
            <span className='text-2xl font-bold font-mono text-text-primary tracking-tight'>
              {total > 0 ? `${usedPercent.toFixed(0)}%` : "—"}
            </span>
          )}
        </div>

        {!isDragging && (
          <div className='absolute inset-0 z-20 rounded-full bg-surface-overlay opacity-0 group-hover/circle:opacity-100 transition-opacity duration-200 flex flex-col items-center justify-center text-center p-3'>
            <UploadCloud className='w-5 h-5 text-accent mb-1' />
            <span className='text-[11px] font-semibold text-text-primary'>Scan or Drop</span>
            <span className='text-[10px] text-text-secondary mt-0.5'>folder / volume</span>
          </div>
        )}
      </div>

      <div className='flex-1 space-y-4 w-full text-center md:text-left'>
        <div className='min-w-0'>
          <div className='flex items-center justify-center md:justify-start gap-2'>
            <h2 className='text-sm font-semibold text-text-primary truncate'>{systemDrive.name || "Primary Disk"}</h2>
            {systemDrive.file_system && (
              <span className='text-[10px] font-mono font-medium uppercase px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-text-secondary'>
                {systemDrive.file_system}
              </span>
            )}
          </div>
          <p className='text-xs text-text-secondary truncate mt-0.5'>{systemDrive.mount_point} · Click the ring or drop a folder to scan</p>
        </div>

        <div className='grid grid-cols-2 sm:grid-cols-4 gap-3'>
          <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2.5'>
            <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Total</span>
            <span className='text-sm font-semibold text-text-primary font-mono mt-0.5 block'>{totalStr}</span>
          </div>
          <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2.5'>
            <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Used</span>
            <span className='text-sm font-semibold text-text-primary font-mono mt-0.5 block'>{usedStr}</span>
          </div>
          <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2.5'>
            <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>Available</span>
            <span className='text-sm font-semibold text-accent font-mono mt-0.5 block'>{availableStr}</span>
          </div>
          <div className='rounded-lg bg-surface-subtle border border-surface-border px-3.5 py-2.5'>
            <span className='block text-[10px] font-medium text-text-secondary uppercase tracking-wider'>File System</span>
            <span className='text-sm font-semibold text-text-primary font-mono mt-0.5 block'>
              {systemDrive.file_system ? systemDrive.file_system.toUpperCase() : "—"}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
});

VolumeDetailsCard.displayName = "VolumeDetailsCard";
