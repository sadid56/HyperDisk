import React, { useMemo, useCallback } from "react";
import { useQuery } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, HardDrive, FileSearch, Trash2, ArrowRight, Clock, Folder } from "lucide-react";
import { useScanHistory } from "../../hooks/useScanHistory";
import { formatBytes } from "../../utils/formatters";
import { getPathBasename } from "../../utils/pathUtils";
import { UserFolder } from "../../types";

interface TargetSelectorCardProps {
  onScanPath: (path: string) => void;
  onSelectFolder?: () => void;
  onNavigateTab: (tab: string) => void;
  folders?: UserFolder[];
}

const MAX_VISIBLE_RECENT = 5;
const MAX_VISIBLE_FOLDERS = 5;

const formatScanTime = (timestamp: number) => {
  const date = new Date(timestamp);
  const now = new Date();

  const isToday = date.toDateString() === now.toDateString();
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const isYesterday = date.toDateString() === yesterday.toDateString();

  const timeStr = date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

  if (isToday) return `Today, ${timeStr}`;
  if (isYesterday) return `Yesterday, ${timeStr}`;
  return `${date.toLocaleDateString(undefined, { month: "short", day: "numeric" })}, ${timeStr}`;
};

export const TargetSelectorCard: React.FC<TargetSelectorCardProps> = React.memo(
  ({ onScanPath, onNavigateTab, folders = [] }) => {
    const { recentScans, clearHistory } = useScanHistory();

    const homeQuery = useQuery({
      queryKey: ["home-folder"],
      queryFn: () => invoke<string>("get_home_folder"),
      staleTime: Infinity,
    });

    const homePath = homeQuery.data || null;

    const existingFolders = useMemo(() => folders.filter((f) => f.exists !== false), [folders]);

    const maxFolderSize = useMemo(() => existingFolders.reduce((max, f) => Math.max(max, f.size || 0), 0), [existingFolders]);

    const visibleFolders = useMemo(() => existingFolders.slice(0, MAX_VISIBLE_FOLDERS), [existingFolders]);

    const visibleRecent = useMemo(
      () =>
        recentScans.slice(0, MAX_VISIBLE_RECENT).map((item) => ({
          path: item.path,
          timestamp: item.timestamp,
          basename: item.path === "/" ? "/" : getPathBasename(item.path),
          timeLabel: formatScanTime(item.timestamp),
        })),
      [recentScans],
    );

    const handleScanHome = useCallback(() => {
      onScanPath(homePath || "~");
    }, [homePath, onScanPath]);

    const quickActions = useMemo(
      () => [
        {
          title: "Scan Home Folder",
          subtitle: homePath || "Analyze user directory",
          icon: FolderOpen,
          onClick: handleScanHome,
        },
        {
          title: "All Volumes",
          subtitle: "Inspect mounted drives",
          icon: HardDrive,
          onClick: () => onNavigateTab("volumes"),
        },
        {
          title: "Large Files",
          subtitle: "Find space-heavy files",
          icon: FileSearch,
          onClick: () => onNavigateTab("large-files"),
        },
        {
          title: "System Cleanup",
          subtitle: "Review caches and junk",
          icon: Trash2,
          onClick: () => onNavigateTab("cleanup"),
        },
      ],
      [homePath, handleScanHome, onNavigateTab],
    );

    return (
      <div className='space-y-5'>
        <div className='grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3'>
          {quickActions.map((action) => {
            const Icon = action.icon;
            return (
              <button
                key={action.title}
                type='button'
                onClick={action.onClick}
                className='group text-left p-4 rounded-xl border border-surface-border bg-surface hover:bg-surface-hover hover:border-border-strong transition-colors flex flex-col justify-between gap-3 cursor-pointer'
              >
                <div className='flex items-center justify-between w-full'>
                  <div className='w-8 h-8 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center text-text-secondary group-hover:text-accent transition-colors'>
                    <Icon className='w-4 h-4' />
                  </div>
                  <ArrowRight className='w-3.5 h-3.5 text-text-muted group-hover:text-text-primary group-hover:translate-x-0.5 transition-all' />
                </div>
                <div className='min-w-0'>
                  <div className='text-xs font-semibold text-text-primary truncate'>{action.title}</div>
                  <div className='text-[11px] text-text-secondary truncate mt-0.5'>{action.subtitle}</div>
                </div>
              </button>
            );
          })}
        </div>

        <div className='grid grid-cols-1 lg:grid-cols-2 gap-4'>
          <div className='rounded-xl border border-surface-border bg-surface p-4 flex flex-col space-y-3'>
            <div className='flex items-center justify-between'>
              <h4 className='text-[11px] font-semibold text-text-secondary uppercase tracking-wider'>Recent Scans</h4>
              {recentScans.length > 0 && (
                <button
                  type='button'
                  onClick={clearHistory}
                  className='text-[11px] text-text-muted hover:text-text-primary transition-colors cursor-pointer'
                >
                  Clear
                </button>
              )}
            </div>

            {visibleRecent.length === 0 ? (
              <div className='flex-1 flex flex-col items-center justify-center py-8 text-center gap-2'>
                <Clock className='w-5 h-5 text-text-muted' />
                <p className='text-xs text-text-secondary'>No scans recorded yet.</p>
                <p className='text-[11px] text-text-muted'>Scan a disk or folder to see your recent history.</p>
              </div>
            ) : (
              <div className='space-y-2'>
                {visibleRecent.map((item) => (
                  <button
                    key={`${item.path}-${item.timestamp}`}
                    type='button'
                    onClick={() => onScanPath(item.path)}
                    className='w-full text-left group flex items-center justify-between gap-3 p-2.5 rounded-lg border border-surface-border bg-surface-subtle hover:bg-surface-hover hover:border-border-strong transition-colors cursor-pointer'
                  >
                    <div className='flex items-center gap-2.5 min-w-0'>
                      <Folder className='w-4 h-4 text-text-secondary group-hover:text-accent shrink-0 transition-colors' />
                      <div className='min-w-0'>
                        <span className='text-xs font-medium text-text-primary block truncate'>{item.basename}</span>
                        <span className='text-[10px] text-text-muted font-mono block truncate' title={item.path}>
                          {item.path}
                        </span>
                      </div>
                    </div>
                    <span className='text-[10px] text-text-secondary shrink-0 font-mono'>{item.timeLabel}</span>
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className='rounded-xl border border-surface-border bg-surface p-4 flex flex-col space-y-3'>
            <div className='flex items-center justify-between'>
              <h4 className='text-[11px] font-semibold text-text-secondary uppercase tracking-wider'>User Folders</h4>
              <button
                type='button'
                onClick={() => onNavigateTab("folders")}
                className='text-[11px] text-text-muted hover:text-text-primary transition-colors cursor-pointer'
              >
                View All
              </button>
            </div>

            {existingFolders.length === 0 ? (
              <div className='flex-1 flex flex-col items-center justify-center py-8 text-center gap-2'>
                <FolderOpen className='w-5 h-5 text-text-muted' />
                <p className='text-xs text-text-secondary'>No user folders available.</p>
              </div>
            ) : (
              <div className='space-y-2'>
                {visibleFolders.map((folder) => {
                  const hasSize = typeof folder.size === "number";
                  const ratio = hasSize && maxFolderSize > 0 ? Math.min(100, Math.round(((folder.size || 0) / maxFolderSize) * 100)) : 0;

                  return (
                    <button
                      key={folder.path}
                      type='button'
                      onClick={() => onScanPath(folder.path)}
                      className='w-full text-left group p-2.5 rounded-lg border border-surface-border bg-surface-subtle hover:bg-surface-hover hover:border-border-strong transition-colors space-y-1.5 cursor-pointer'
                    >
                      <div className='flex items-center justify-between gap-3'>
                        <span className='text-xs font-medium text-text-primary truncate'>{folder.name}</span>
                        <span className='text-[11px] font-mono text-text-secondary shrink-0'>
                          {hasSize ? formatBytes(folder.size!) : "Calculating..."}
                        </span>
                      </div>
                      <div className='h-1 w-full rounded-full bg-track overflow-hidden'>
                        <div
                          className='h-full rounded-full bg-accent-emphasis transition-all duration-500'
                          style={{ width: `${ratio}%` }}
                        />
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    );
  },
);

TargetSelectorCard.displayName = "TargetSelectorCard";
