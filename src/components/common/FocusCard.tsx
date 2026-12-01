import React from 'react';
import { Info } from "lucide-react";
import { FileNode } from '../../types';
import { formatBytes, getFileCategory } from '../../utils/formatters';
import { getFullPath } from '../../utils/pathUtils';

interface FocusCardProps {
  node: FileNode | null;
  flatNodes: FileNode[];
}

export const FocusCard: React.FC<FocusCardProps> = React.memo(({ node, flatNodes }) => {
  if (!node) {
    return (
      <div className='bg-surface border-t border-surface-border px-5 py-3 flex items-center justify-center text-text-muted text-xs gap-2'>
        <Info className='w-4 h-4 text-text-muted' />
        <span>Hover or select an item to inspect details</span>
      </div>
    );
  }

  const category = getFileCategory(node.name, node.isDirectory);
  const resolvedPath = getFullPath(node.id, flatNodes);

  return (
    <div className='bg-surface border-t border-surface-border px-5 py-3 flex flex-wrap items-center justify-between gap-4 text-xs'>
      <div className='flex items-center gap-3 min-w-0 flex-1'>
        <div className='w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center shrink-0'>
          <category.Icon className={`w-4.5 h-4.5 ${category.color}`} />
        </div>
        <div className='min-w-0 flex-1'>
          <div className='flex items-center gap-2'>
            <h3 className='font-semibold text-text-primary truncate text-xs' title={node.name}>
              {node.name || "/"}
            </h3>
            {node.isDirectory && node.childIds && (
              <span className='text-[10px] font-mono text-text-muted'>
                {node.childIds.length} items
              </span>
            )}
          </div>
          <p className='text-[11px] text-text-secondary font-mono truncate mt-0.5' title={resolvedPath}>
            {resolvedPath}
          </p>
        </div>
      </div>

      <div className='flex items-center gap-2.5 shrink-0'>
        {node.isSymlink && (
          <span className='px-1.5 py-0.5 rounded bg-surface-subtle text-[10px] text-text-secondary border border-surface-border font-semibold select-none' title="Symbolic Link (Skipped to prevent double counting)">
            Symlink
          </span>
        )}
        <span className='text-xs font-semibold font-mono text-accent'>{formatBytes(node.size)}</span>
      </div>
    </div>
  );
});
