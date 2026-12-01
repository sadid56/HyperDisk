import React from "react";
import { ArrowRight } from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { UserFolder } from "../../types";
import { getFolderTheme } from "../../utils/folderThemes";

interface FolderCardProps {
  folder: UserFolder;
  maxSize?: number;
  isScanning: boolean;
  onScanPath: (path: string) => void;
}

export const FolderCard: React.FC<FolderCardProps> = ({
  folder,
  maxSize = 0,
  isScanning,
  onScanPath,
}) => {
  const theme = getFolderTheme(folder.name);
  const FolderIcon = theme.Icon;
  const hasSize = folder.size !== undefined && folder.size !== null;
  const ratio =
    hasSize && maxSize > 0
      ? Math.min(100, Math.round(((folder.size || 0) / maxSize) * 100))
      : 0;

  return (
    <button
      type='button'
      disabled={isScanning}
      onClick={() => !isScanning && onScanPath(folder.path)}
      className={`group text-left rounded-xl border border-surface-border bg-surface hover:bg-surface-hover hover:border-border-strong p-4 flex flex-col gap-3 w-full transition-colors cursor-pointer ${
        isScanning ? "opacity-60 cursor-not-allowed" : ""
      }`}
    >
      <div className='flex items-center justify-between gap-3 w-full'>
        <div className='min-w-0 flex-1 flex items-center gap-3'>
          <div
            className={`w-10 h-10 rounded-lg border flex items-center justify-center shrink-0 ${theme.color}`}
          >
            <FolderIcon className='w-5 h-5' />
          </div>
          <div className='min-w-0 flex-1'>
            <div className='flex items-center justify-between gap-2'>
              <h4 className='text-sm font-semibold text-text-primary truncate'>{folder.name}</h4>
              {hasSize ? (
                <span className='text-xs font-semibold text-text-secondary font-mono shrink-0'>
                  {formatBytes(folder.size!)}
                </span>
              ) : (
                <span className='text-[10px] font-medium text-warning font-mono bg-warning/10 border border-warning/20 px-1.5 py-0.5 rounded shrink-0'>
                  Access Required
                </span>
              )}
            </div>
            <p className='text-[11px] text-text-muted font-mono truncate mt-0.5'>{folder.path}</p>
          </div>
        </div>
        <ArrowRight className='w-4 h-4 text-text-muted group-hover:text-text-primary group-hover:translate-x-0.5 transition-all shrink-0' />
      </div>

      {/* Proportional Size Bar */}
      <div className='h-1.5 w-full rounded-full bg-track overflow-hidden'>
        <div
          className='h-full rounded-full bg-accent-emphasis transition-all duration-500'
          style={{ width: `${ratio}%` }}
        />
      </div>
    </button>
  );
};
