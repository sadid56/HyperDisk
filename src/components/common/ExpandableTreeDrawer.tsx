import React from "react";
import { ChevronDown, Copy, ExternalLink, Loader2, Trash2 } from "lucide-react";
import { Skeleton } from "../ui/Skeleton";

interface LoadMoreButtonProps {
  remainingCount?: number;
  pageSize?: number;
  isLoading?: boolean;
  onClick: () => void;
  variant?: "inline" | "page";
}

export const LoadMoreButton: React.FC<LoadMoreButtonProps> = ({
  remainingCount,
  pageSize = 10,
  isLoading = false,
  onClick,
  variant = "inline",
}) => {
  const nextBatch = remainingCount !== undefined ? Math.min(pageSize, remainingCount) : pageSize;

  return (
    <button
      type='button'
      disabled={isLoading}
      onClick={onClick}
      className={
        variant === "page"
          ? "w-full py-2.5 px-4 rounded-xl border border-surface-border bg-surface hover:bg-surface-hover hover:border-border-strong text-xs font-medium text-text-secondary hover:text-text-primary transition-colors flex items-center justify-center gap-2 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
          : "w-full mt-1 py-1.5 px-2.5 rounded-lg border border-surface-border/60 bg-surface/40 hover:bg-surface-hover/70 hover:border-surface-border text-[11px] font-medium text-text-secondary hover:text-text-primary transition-colors flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
      }
    >
      {isLoading ? (
        <>
          <Loader2 className='w-3.5 h-3.5 animate-spin' />
          <span>Loading...</span>
        </>
      ) : (
        <>
          <ChevronDown className='w-3.5 h-3.5' />
          <span>
            Load {nextBatch} more
            {remainingCount !== undefined ? ` (${remainingCount} remaining)` : ""}
          </span>
        </>
      )}
    </button>
  );
};

interface ExpandableTreeDrawerProps {
  isExpanded: boolean;
  loading?: boolean;
  isEmpty?: boolean;
  emptyMessage?: string;
  hasMore?: boolean;
  isLoadingMore?: boolean;
  remainingCount?: number;
  pageSize?: number;
  onLoadMore?: () => void;
  children: React.ReactNode;
}

export const ExpandableTreeDrawer: React.FC<ExpandableTreeDrawerProps> = ({
  isExpanded,
  loading = false,
  isEmpty = false,
  emptyMessage = "No items found.",
  hasMore = false,
  isLoadingMore = false,
  remainingCount,
  pageSize = 10,
  onLoadMore,
  children,
}) => {
  return (
    <div
      className={`grid transition-[grid-template-rows,opacity] duration-200 ease-out ${
        isExpanded ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0"
      }`}
    >
      <div className='overflow-hidden'>
        <div className='border-t border-surface-border/60 bg-surface-subtle/40 px-3.5 py-2'>
          <div className='ml-3.5 pl-3.5 border-l border-surface-border/80 space-y-1'>
            {loading ? (
              [0, 1, 2].map((idx) => (
                <div
                  key={idx}
                  className='flex items-center justify-between gap-2.5 px-2.5 py-1.5 rounded-lg bg-surface/50 border border-surface-border/40'
                >
                  <div className='flex items-center gap-2.5 min-w-0 flex-1'>
                    <Skeleton width={14} height={14} rounded='sm' delayMs={idx * 45} />
                    <Skeleton width={180 - idx * 25} height={11} rounded='sm' delayMs={idx * 45 + 30} />
                  </div>
                  <Skeleton width={48} height={11} rounded='sm' delayMs={idx * 45 + 60} />
                </div>
              ))
            ) : isEmpty ? (
              <p className='px-2.5 py-2 text-[11px] text-text-muted'>{emptyMessage}</p>
            ) : (
              <>
                {children}
                {hasMore && onLoadMore && (
                  <LoadMoreButton
                    remainingCount={remainingCount}
                    pageSize={pageSize}
                    isLoading={isLoadingMore}
                    onClick={onLoadMore}
                    variant='inline'
                  />
                )}
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

interface TreeRowActionsProps {
  path: string;
  onCopyPath: (path: string) => void;
  onRevealPath: (path: string) => void;
  onDelete?: () => void;
  deleteDisabled?: boolean;
  deleteTitle?: string;
  deleteAriaLabel?: string;
}

export const TreeRowActions: React.FC<TreeRowActionsProps> = ({
  path,
  onCopyPath,
  onRevealPath,
  onDelete,
  deleteDisabled = false,
  deleteTitle = "Delete item",
  deleteAriaLabel,
}) => (
  <div className='flex items-center gap-0.5 shrink-0'>
    <button
      type='button'
      onClick={() => onCopyPath(path)}
      className='p-1 rounded-md text-text-muted/60 group-hover:text-text-muted hover:text-text-primary hover:bg-surface-hover transition-colors cursor-pointer'
      title='Copy path'
      aria-label={`Copy path ${path}`}
    >
      <Copy className='w-3.5 h-3.5' />
    </button>
    <button
      type='button'
      onClick={() => onRevealPath(path)}
      className='p-1 rounded-md text-text-muted/60 group-hover:text-text-muted hover:text-text-primary hover:bg-surface-hover transition-colors cursor-pointer'
      title='Reveal in File Manager'
      aria-label={`Reveal ${path} in File Manager`}
    >
      <ExternalLink className='w-3.5 h-3.5' />
    </button>
    {onDelete && (
      <button
        type='button'
        disabled={deleteDisabled}
        onClick={onDelete}
        className='p-1 rounded-md text-text-muted/60 group-hover:text-danger/80 hover:text-danger hover:bg-danger/10 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed'
        title={deleteTitle}
        aria-label={deleteAriaLabel ?? `${deleteTitle} ${path}`}
      >
        <Trash2 className='w-3.5 h-3.5' />
      </button>
    )}
  </div>
);
