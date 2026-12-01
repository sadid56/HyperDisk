import React, { useMemo, useState, useRef, useCallback } from 'react';
import { MoreVertical, Search } from 'lucide-react';
import { FileNode } from '../../types';
import { formatBytes, formatDate, getFileCategory } from "../../utils/formatters";
import { Skeleton } from "../../components/ui/Skeleton";

interface FileListItemProps {
  child: FileNode;
  parentSize: number;
  isScanning?: boolean;
  isHovered: boolean;
  isSelected: boolean;
  registerRowRef: (id: number, el: HTMLDivElement | null) => void;
  onSelectNode: (node: FileNode) => void;
  onNavigate: (nodeId: number) => void;
  onHoverNode: (node: FileNode | null) => void;
  onContextMenu: (e: React.MouseEvent, node: FileNode) => void;
}

const FileListItem = React.memo<FileListItemProps>(({
  child,
  parentSize,
  isScanning = false,
  isHovered,
  isSelected,
  registerRowRef,
  onSelectNode,
  onNavigate,
  onHoverNode,
  onContextMenu
}) => {
  const category = getFileCategory(child.name, child.isDirectory);
  const Icon = category.Icon;
  const pct = parentSize > 0 && !child.isSymlink ? Math.min(100, (child.size / parentSize) * 100) : 0;
  const isWaitingForSize = isScanning && child.isDirectory && !child.isSymlink && child.size === 0;

  const handleRowRef = useCallback(
    (el: HTMLDivElement | null) => registerRowRef(child.id, el),
    [registerRowRef, child.id]
  );

  return (
    <div
      ref={handleRowRef}
      onClick={() => onSelectNode(child)}
      onDoubleClick={() => { if (child.isDirectory) onNavigate(child.id); }}
      onMouseEnter={() => onHoverNode(child)}
      onMouseLeave={() => onHoverNode(null)}
      onContextMenu={(e) => onContextMenu(e, child)}
      className={`group flex items-center gap-3 px-4 py-2.5 transition-colors cursor-pointer text-xs border-l-2 border-b ${
        isHovered || isSelected
          ? "bg-surface-hover border-accent border-b-transparent"
          : "bg-transparent border-transparent border-b-surface-border/60 hover:bg-surface"
      }`}
    >
      <Icon className={`w-4 h-4 shrink-0 ${category.color}`} />

      <div className='flex-1 min-w-0 space-y-1'>
        <div className='flex items-center justify-between gap-2'>
          <span className='font-medium text-text-primary truncate' title={child.name}>
            {child.name}
          </span>
          {!child.isSymlink && parentSize > 0 && (
            <span className='text-[10px] font-mono tabular-nums text-text-muted shrink-0'>
              {isWaitingForSize ? "…" : pct >= 0.1 ? `${pct.toFixed(1)}%` : "<0.1%"}
            </span>
          )}
        </div>
        {!child.isSymlink && parentSize > 0 ? (
          <div className='h-1 w-full rounded-full bg-track overflow-hidden'>
            <div
              className={`h-full rounded-full bg-accent-emphasis transition-[width] duration-200 ease-out ${
                isWaitingForSize ? "animate-pulse opacity-40" : ""
              }`}
              style={{ width: `${isWaitingForSize ? 18 : Math.max(pct > 0 ? 2 : 0, pct)}%` }}
            />
          </div>
        ) : child.createdAt ? (
          <p className='text-[10px] text-text-muted'>{formatDate(child.createdAt)}</p>
        ) : null}
      </div>

      {child.isSymlink ? (
        <span
          className='px-1.5 py-0.5 rounded bg-surface-subtle text-[10px] text-text-secondary border border-surface-border font-semibold shrink-0 select-none'
          title="Symbolic Link (Skipped to prevent double counting)"
        >
          Symlink
        </span>
      ) : isWaitingForSize ? (
        <div className='w-16 flex justify-end shrink-0'>
          <Skeleton width={46} height={12} rounded='sm' />
        </div>
      ) : (
        <span className='font-mono tabular-nums text-[11px] text-text-secondary font-semibold shrink-0 w-16 text-right'>
          {formatBytes(child.size)}
        </span>
      )}

      <button
        onClick={(e) => { e.stopPropagation(); onContextMenu(e, child); }}
        className='p-1 rounded-md text-text-muted hover:text-text-primary hover:bg-surface-hover opacity-0 group-hover:opacity-100 transition-opacity'
        title='More actions'
        aria-label='More actions'
      >
        <MoreVertical className='w-4 h-4' />
      </button>
    </div>
  );
});

FileListItem.displayName = "FileListItem";

interface FileListProps {
  activeNode: FileNode | null;
  flatNodes: FileNode[];
  searchQuery: string;
  isScanning?: boolean;
  showHidden?: boolean;
  hoveredNode: FileNode | null;
  selectedNode: FileNode | null;
  onHoverNode: (node: FileNode | null) => void;
  onSelectNode: (node: FileNode) => void;
  onNavigate: (nodeId: number) => void;
  onContextMenu: (e: React.MouseEvent, node: FileNode) => void;
}

const MAX_SEARCH_RESULTS = 100;
const INITIAL_LIMIT = 100;
const PAGE_SIZE = 150;

export const FileList: React.FC<FileListProps> = React.memo(
  ({ activeNode, flatNodes, searchQuery, isScanning = false, showHidden = true, hoveredNode, selectedNode, onHoverNode, onSelectNode, onNavigate, onContextMenu }) => {
    const isSearching = searchQuery.trim().length > 0;
    const [limit, setLimit] = useState(INITIAL_LIMIT);
    const [prevActiveNodeId, setPrevActiveNodeId] = useState<number | null>(null);

    const listContainerRef = useRef<HTMLDivElement | null>(null);

    if ((activeNode?.id ?? null) !== prevActiveNodeId) {
      if (limit !== INITIAL_LIMIT) setLimit(INITIAL_LIMIT);
      setPrevActiveNodeId(activeNode?.id ?? null);
    }

    const { visibleChildren, totalCount, hiddenCount } = useMemo(() => {
      if (!activeNode) return { visibleChildren: [] as FileNode[], totalCount: 0, hiddenCount: 0 };

      if (isSearching) {
        const q = searchQuery.toLowerCase().trim();
        const matches: FileNode[] = [];
        for (let i = 0; i < flatNodes.length && matches.length < MAX_SEARCH_RESULTS; i++) {
          const node = flatNodes[i];
          if (node && node.name && node.name.toLowerCase().includes(q)) {
            if (!showHidden && node.name.startsWith(".")) continue;
            matches.push(node);
          }
        }
        return { visibleChildren: matches, totalCount: matches.length, hiddenCount: 0 };
      }

      const ids = Array.isArray(activeNode.childIds) ? activeNode.childIds : [];
      const filtered: FileNode[] = [];
      let hidden = 0;
      for (let i = 0; i < ids.length; i++) {
        const node = flatNodes[ids[i]];
        if (!node) continue;
        if (!showHidden && node.name.startsWith(".")) {
          hidden++;
          continue;
        }
        filtered.push(node);
      }

      return {
        visibleChildren: filtered.slice(0, limit),
        totalCount: filtered.length,
        hiddenCount: hidden,
      };
    }, [activeNode, flatNodes, searchQuery, isSearching, limit, showHidden]);

    const registerRowRef = useCallback((_id: number, _el: HTMLDivElement | null) => {}, []);

    if (!activeNode || (isScanning && visibleChildren.length === 0)) {
      return (
        <div className='flex-1 flex flex-col min-h-0'>
          <div className='flex-1 overflow-hidden divide-y divide-surface-border/50'>
            {Array.from({ length: 12 }).map((_, i) => (
              <div key={i} className='flex items-center gap-3 px-4 py-2.5 border-l-2 border-transparent'>
                <Skeleton width={16} height={16} rounded='sm' className='shrink-0' delayMs={i * 50} />
                <div className='flex-1 min-w-0'>
                  <div className='flex items-center justify-between gap-2'>
                    <Skeleton height={12} rounded='sm' style={{ width: `${40 + ((i * 17) % 45)}%` }} delayMs={i * 50} />
                    <Skeleton width={48} height={12} rounded='sm' className='shrink-0' delayMs={i * 50} />
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      );
    }

    if (totalCount === 0) {
      return (
        <div className='flex-1 flex items-center justify-center p-6 text-text-muted text-xs font-medium text-center'>
          {isSearching
            ? `No matches found for "${searchQuery}"`
            : hiddenCount > 0
              ? `Only hidden dot-files (${hiddenCount}) in this folder.`
              : "This folder contains no items."}
        </div>
      );
    }

    const showMore = !isSearching && totalCount > limit;
    const remaining = totalCount - limit;

    return (
      <div className='flex-1 flex flex-col min-h-0'>
        {isSearching && (
          <div className='px-4 py-1.5 bg-accent-soft border-b border-accent/25 text-[11px] text-accent font-medium flex items-center justify-between'>
            <span className='flex items-center gap-1.5'>
              <Search className='w-3 h-3' />
              Showing top {visibleChildren.length} search matches
            </span>
            <span className='text-[10px] text-text-secondary'>Limited for speed</span>
          </div>
        )}

        <div
          ref={listContainerRef}
          className='relative flex-1 overflow-y-scroll overflow-x-hidden scrollbar-stable divide-y divide-surface-border/50'
        >
          {visibleChildren.map((child) => (
            <FileListItem
              key={child.id}
              child={child}
              parentSize={activeNode?.size ?? 0}
              isScanning={isScanning}
              isHovered={hoveredNode?.id === child.id}
              isSelected={selectedNode?.id === child.id}
              registerRowRef={registerRowRef}
              onSelectNode={onSelectNode}
              onNavigate={onNavigate}
              onHoverNode={onHoverNode}
              onContextMenu={onContextMenu}
            />
          ))}

          {showMore && (
            <div className='p-3.5 flex justify-center bg-surface/10 border-t border-surface-border/30'>
              <button
                onClick={() => setLimit((prev) => prev + PAGE_SIZE)}
                className='px-4 py-1.5 rounded-lg text-xs font-semibold text-accent border border-accent/25 bg-accent-soft hover:opacity-90 transition-opacity cursor-pointer'
              >
                Show more (+{remaining} items remaining)
              </button>
            </div>
          )}
        </div>
      </div>
    );
  },
);

FileList.displayName = "FileList";