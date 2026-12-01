import React, { useMemo } from "react";
import { UserFolder } from "../types";
import { FolderCard } from "../features/folders/FolderCard";

interface FoldersPageProps {
  folders: UserFolder[];
  isScanning: boolean;
  onScanPath: (path: string) => void;
}

export const FoldersPage: React.FC<FoldersPageProps> = ({
  folders,
  isScanning,
  onScanPath,
}) => {
  const sortedFolders = useMemo(() => {
    return [...folders].sort((a, b) => {
      const aSize = a.size !== undefined && a.size !== null ? a.size : -1;
      const bSize = b.size !== undefined && b.size !== null ? b.size : -1;
      return bSize - aSize;
    });
  }, [folders]);

  const maxSize = useMemo(() => {
    return sortedFolders.reduce((max, f) => Math.max(max, f.size || 0), 0);
  }, [sortedFolders]);

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-6'>
        <div className='flex items-center justify-between border-b border-surface-border pb-4'>
          <div>
            <h2 className='text-lg font-semibold text-text-primary'>System Folders</h2>
            <p className='text-xs text-text-secondary mt-0.5'>
              Quick access shortcuts to analyze major user-profile directories.
            </p>
          </div>
        </div>

        <div className='grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4'>
          {sortedFolders.map((folder) => (
            <FolderCard
              key={folder.path}
              folder={folder}
              maxSize={maxSize}
              isScanning={isScanning}
              onScanPath={onScanPath}
            />
          ))}
        </div>
      </div>
    </div>
  );
};
