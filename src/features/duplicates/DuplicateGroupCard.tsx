import React from "react";
import { ChevronDown, Copy, File } from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { Card } from "../../components/ui/Card";
import {
  ExpandableTreeDrawer,
  TreeRowActions,
} from "../../components/common/ExpandableTreeDrawer";
import {
  DEFAULT_PAGE_SIZE,
  usePaginatedItems,
} from "../../hooks/usePaginatedItems";
import { DuplicateGroup } from "../../types";

interface DuplicateGroupCardProps {
  group: DuplicateGroup;
  isExpanded: boolean;
  onToggleExpand: (key: string) => void;
  onDeleteClick: (path: string) => void;
  onRevealClick: (path: string) => void;
  onCopyPath: (path: string) => void;
}

export const DuplicateGroupCard = React.memo(function DuplicateGroupCard({
  group,
  isExpanded,
  onToggleExpand,
  onDeleteClick,
  onRevealClick,
  onCopyPath,
}: DuplicateGroupCardProps) {
  const groupKey = group.paths[0];

  const {
    visibleItems,
    hasMore,
    remainingCount,
    loadMore,
  } = usePaginatedItems(group.paths, DEFAULT_PAGE_SIZE, isExpanded);

  const handleRowKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onToggleExpand(groupKey);
    }
  };

  return (
    <Card
      variant="default"
      padding="none"
      className={`overflow-hidden transition-colors ${
        isExpanded ? "border-accent/35" : "hover:border-border-strong"
      }`}
    >
      {/* Header Row — entire row toggles the duplicate copies tree */}
      <div
        role="button"
        tabIndex={0}
        aria-expanded={isExpanded}
        onClick={() => onToggleExpand(groupKey)}
        onKeyDown={handleRowKeyDown}
        className="p-3.5 flex items-center justify-between gap-4 cursor-pointer select-none focus:outline-none focus-visible:ring-1 focus-visible:ring-accent/50 rounded-xl"
      >
        <div className="flex items-center gap-3 min-w-0 flex-1">
          <ChevronDown
            className={`w-4 h-4 shrink-0 text-text-muted transition-transform duration-200 ${
              isExpanded ? "rotate-0 text-accent" : "-rotate-90"
            }`}
          />

          <div className="w-9 h-9 rounded-lg bg-accent/10 text-accent border border-accent/20 flex items-center justify-center shrink-0">
            <Copy className="w-4 h-4" />
          </div>

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <h4 className="text-sm font-semibold text-text-primary truncate max-w-[280px]">
                {group.name}
              </h4>
              <span className="inline-flex items-center px-1.5 py-0.5 rounded text-[10px] font-medium bg-surface-subtle text-text-secondary border border-surface-border">
                {group.count} copies
              </span>
            </div>

            <p
              className="text-[11px] text-text-muted font-mono truncate mt-0.5"
              title={group.paths[0]}
            >
              {formatBytes(group.size)} each · {group.paths[0]}
            </p>
          </div>
        </div>

        {/* Right: Reclaimable Waste Summary */}
        <div className="text-right shrink-0">
          <div className="text-sm font-semibold font-mono text-danger tabular-nums">
            {formatBytes(group.total_waste)}
          </div>
          <div className="text-[10px] font-mono text-text-muted">wasted</div>
        </div>
      </div>

      {/* Expandable Copies Tree — 10 items at a time */}
      <ExpandableTreeDrawer
        isExpanded={isExpanded}
        isEmpty={group.paths.length === 0}
        hasMore={hasMore}
        remainingCount={remainingCount}
        pageSize={DEFAULT_PAGE_SIZE}
        onLoadMore={loadMore}
      >
        {visibleItems.map((path, pIdx) => {
          const isKeeper = pIdx === 0;
          return (
            <div
              key={path}
              className="group flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg bg-surface/50 hover:bg-surface-hover/70 border border-surface-border/40 hover:border-surface-border/80 transition-colors"
            >
              <File className="w-3.5 h-3.5 shrink-0 text-text-muted" />

              {isKeeper ? (
                <span className="w-14 shrink-0 px-1.5 py-0.5 rounded bg-success/10 border border-success/25 text-[10px] font-medium text-success text-center">
                  Keep
                </span>
              ) : (
                <span className="w-14 shrink-0 px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border/70 text-[10px] font-medium text-text-secondary text-center">
                  Copy
                </span>
              )}

              <span
                className="flex-1 min-w-0 font-mono text-[11px] text-text-secondary/90 truncate"
                title={path}
              >
                {path}
              </span>

              <TreeRowActions
                path={path}
                onCopyPath={onCopyPath}
                onRevealPath={onRevealClick}
                onDelete={!isKeeper ? () => onDeleteClick(path) : undefined}
                deleteTitle="Move duplicate copy to Trash"
                deleteAriaLabel={`Trash duplicate copy ${path}`}
              />
            </div>
          );
        })}
      </ExpandableTreeDrawer>
    </Card>
  );
});
