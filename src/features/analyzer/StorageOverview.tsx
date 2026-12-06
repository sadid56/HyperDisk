import React, { useRef, useEffect, useMemo, useCallback } from "react";
import { ArrowLeft, ChevronRight, Folder, Layers, Pause, Play } from "lucide-react";
import { FileNode } from "../../types";
import { formatBytes } from "../../utils/formatters";
import { Button } from "../../components/ui/Button";
import { Skeleton } from "../../components/ui/Skeleton";

interface StorageOverviewProps {
  activeNode: FileNode | null;
  flatNodes: FileNode[];
  breadcrumbIds: number[];
  totalItems: number;
  isScanning?: boolean;
  isPaused?: boolean;
  onNavigate: (nodeId: number) => void;
  onBackToOrigin: () => void;
  onPauseScan?: () => void;
  onResumeScan?: () => void;
}

interface BreadcrumbBarProps {
  nodes: FileNode[];
  pathKey: string;
  isEmpty: boolean;
  onNavigate: (nodeId: number) => void;
}

const BreadcrumbBar = React.memo<BreadcrumbBarProps>(({ nodes, pathKey, isEmpty, onNavigate }) => {
  const scrollRef = useRef<HTMLDivElement>(null);
  const rafRef = useRef<number | null>(null);

  useEffect(() => {
    if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
    rafRef.current = requestAnimationFrame(() => {
      rafRef.current = null;
      const el = scrollRef.current;
      if (!el) return;
      const target = el.scrollWidth;
      if (Math.abs(el.scrollLeft - target) > 1) {
        el.scrollLeft = target;
      }
    });
    return () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
  }, [pathKey]);

  const containerClass =
    "flex items-center gap-1 overflow-x-auto scrollbar-none min-w-0 flex-1 max-w-xs sm:max-w-md md:max-w-lg lg:max-w-2xl";

  if (isEmpty) {
    return (
      <div ref={scrollRef} className={containerClass}>
        <div className='flex items-center gap-1'>
          <Skeleton width={64} height={20} rounded='sm' />
          <ChevronRight className='w-3 h-3 text-text-muted shrink-0' />
          <Skeleton width={80} height={20} rounded='sm' delayMs={100} />
        </div>
      </div>
    );
  }

  return (
    <nav ref={scrollRef} aria-label='Breadcrumb' className={containerClass}>
      {nodes.map((node, index) => {
        const isLast = index === nodes.length - 1;
        return (
          <React.Fragment key={node.id}>
            <Button
              variant='ghost'
              size='sm'
              onClick={() => onNavigate(node.id)}
              leftIcon={index === 0 ? <Folder className='w-3 h-3' /> : undefined}
              aria-current={isLast ? "page" : undefined}
              className={
                isLast
                  ? "bg-accent-soft! text-accent! font-semibold border border-accent/25! hover:bg-accent-soft! shrink-0 whitespace-nowrap"
                  : "text-text-secondary hover:text-text-primary shrink-0 whitespace-nowrap"
              }
            >
              <span>{node.name || "/"}</span>
            </Button>
            {!isLast && <ChevronRight className='w-3 h-3 text-text-muted shrink-0' />}
          </React.Fragment>
        );
      })}
    </nav>
  );
});

BreadcrumbBar.displayName = "BreadcrumbBar";

export const StorageOverview: React.FC<StorageOverviewProps> = React.memo(
  ({
    activeNode,
    flatNodes,
    breadcrumbIds,
    totalItems,
    isScanning = false,
    isPaused = false,
    onNavigate,
    onBackToOrigin,
    onPauseScan,
    onResumeScan,
  }) => {
    const breadcrumbNodes = useMemo(() => {
      const nodes: FileNode[] = [];
      for (let i = 0; i < breadcrumbIds.length; i++) {
        const node = flatNodes[breadcrumbIds[i]];
        if (node) nodes.push(node);
      }
      return nodes;
    }, [breadcrumbIds, flatNodes]);

    const breadcrumbPathKey = useMemo(() => {
      if (breadcrumbIds.length === 0) return "empty";
      return `${breadcrumbIds.length}:${breadcrumbIds[breadcrumbIds.length - 1]}`;
    }, [breadcrumbIds]);

    const parentId = useMemo(() => {
      const fromBreadcrumb = breadcrumbIds.length >= 2 ? breadcrumbIds[breadcrumbIds.length - 2] : null;
      return fromBreadcrumb ?? activeNode?.parentId ?? null;
    }, [breadcrumbIds, activeNode?.parentId]);

    const handleBack = useCallback(() => {
      if (parentId != null) onNavigate(parentId);
      else onBackToOrigin();
    }, [parentId, onNavigate, onBackToOrigin]);

    const formattedTotal = useMemo(() => totalItems.toLocaleString(), [totalItems]);
    const currentSize = activeNode?.size ?? 0;

    return (
      <div className='bg-surface border-b border-surface-border px-4 py-2.5 flex justify-between items-center gap-3 text-xs'>
        <div className='flex items-center gap-2 min-w-0 flex-1'>
          <Button variant='outline' size='icon' onClick={handleBack} title='Back' aria-label='Go back'>
            <ArrowLeft className='w-3.5 h-3.5' />
          </Button>

          <BreadcrumbBar nodes={breadcrumbNodes} pathKey={breadcrumbPathKey} isEmpty={breadcrumbIds.length === 0} onNavigate={onNavigate} />
        </div>

        <div className='flex items-center gap-4'>
          <div className='h-5 w-px bg-surface-border shrink-0' />

          <div className='flex items-center gap-1.5 text-text-secondary font-medium shrink-0'>
            <Layers className='w-3.5 h-3.5 text-accent' />
            <span className='text-text-primary font-mono font-semibold'>{formattedTotal}</span>
          </div>

          <div className='h-5 w-px bg-surface-border shrink-0' />

          <div className='flex items-center gap-2 text-text-secondary font-medium shrink-0'>
            <span className='text-text-secondary font-medium'>Dir Size</span>
            <span className='text-text-primary font-mono font-semibold'>
              {activeNode ? formatBytes(currentSize) : <Skeleton width={60} height={12} rounded='sm' />}
            </span>
          </div>

          {isScanning &&
            (isPaused
              ? onResumeScan && (
                  <Button
                    variant='outline'
                    size='sm'
                    onClick={onResumeScan}
                    leftIcon={<Play className='w-3 h-3 fill-current' />}
                    className='h-7 px-2.5 text-[11px] bg-accent-soft border-accent/25 text-accent hover:bg-accent-soft/80 shrink-0'
                  >
                    Continue
                  </Button>
                )
              : onPauseScan && (
                  <Button
                    variant='outline'
                    size='sm'
                    onClick={onPauseScan}
                    leftIcon={<Pause className='w-3 h-3' />}
                    className='h-7 px-2.5 text-[11px] shrink-0'
                  >
                    Pause
                  </Button>
                ))}
        </div>
      </div>
    );
  },
);

StorageOverview.displayName = "StorageOverview";
