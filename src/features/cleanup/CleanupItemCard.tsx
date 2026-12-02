import React, { useMemo } from "react";
import { useInfiniteQuery } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, File, Folder, Loader2, Trash2 } from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";
import {
  ExpandableTreeDrawer,
  TreeRowActions,
} from "../../components/common/ExpandableTreeDrawer";
import { DEFAULT_PAGE_SIZE } from "../../hooks/usePaginatedItems";
import { CleanupSuggestion, PagedCleanupDetails } from "../../types";

interface CleanupItemCardProps {
  item: CleanupSuggestion;
  isExpanded: boolean;
  cleaningId: string | null;
  onToggleExpand: (id: string) => void;
  onCleanClick: (id: string, title: string) => void;
  onIndividualDelete: (path: string, name: string, categoryId: string) => void;
  onRevealPath: (path: string) => void;
  onCopyPath: (path: string) => void;
  getIcon: (id: string) => { icon: React.ComponentType<any>; color: string };
}

export const CleanupItemCard = React.memo(function CleanupItemCard({
  item,
  isExpanded,
  cleaningId,
  onToggleExpand,
  onCleanClick,
  onIndividualDelete,
  onRevealPath,
  onCopyPath,
  getIcon,
}: CleanupItemCardProps) {
  const config = getIcon(item.id);
  const Icon = config.icon;
  const isCleaningThis = cleaningId === item.id;
  const isAnyBusy = cleaningId !== null;

  const detailsQuery = useInfiniteQuery({
    queryKey: ["cleanup-details", item.id],
    initialPageParam: 0,
    queryFn: ({ pageParam }) =>
      invoke<PagedCleanupDetails>("fetch_cleanup_details", {
        id: item.id,
        offset: pageParam,
        limit: DEFAULT_PAGE_SIZE,
      }),
    getNextPageParam: (lastPage, allPages) => {
      if (!lastPage.hasMore) return undefined;
      return allPages.reduce((sum, p) => sum + p.items.length, 0);
    },
    enabled: isExpanded,
    staleTime: 15_000,
  });

  const entries = useMemo(
    () => detailsQuery.data?.pages.flatMap((p) => p.items) ?? [],
    [detailsQuery.data],
  );
  const totalCount = detailsQuery.data?.pages[0]?.total ?? 0;
  const remainingCount = Math.max(0, totalCount - entries.length);
  const loadingDetails = detailsQuery.isPending;

  const handleRowKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onToggleExpand(item.id);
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
      {/* Header Row — entire row toggles the category contents tree */}
      <div
        role="button"
        tabIndex={0}
        aria-expanded={isExpanded}
        onClick={() => onToggleExpand(item.id)}
        onKeyDown={handleRowKeyDown}
        className="p-3.5 flex items-center justify-between gap-4 cursor-pointer select-none focus:outline-none focus-visible:ring-1 focus-visible:ring-accent/50 rounded-xl"
      >
        <div className="flex items-center gap-3 min-w-0 flex-1">
          <ChevronDown
            className={`w-4 h-4 shrink-0 text-text-muted transition-transform duration-200 ${
              isExpanded ? "rotate-0 text-accent" : "-rotate-90"
            }`}
          />

          <div
            className={`w-9 h-9 rounded-lg border flex items-center justify-center shrink-0 ${config.color}`}
          >
            <Icon className="w-4 h-4" />
          </div>

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <h4 className="text-sm font-semibold text-text-primary truncate max-w-[280px]">
                {item.title}
              </h4>
              <span
                className={`px-1.5 py-0.5 rounded text-[10px] font-medium border ${
                  item.safety === "review"
                    ? "bg-warning/10 border-warning/25 text-warning"
                    : "bg-success/10 border-success/25 text-success"
                }`}
              >
                {item.safety === "review" ? "Review" : "Safe"}
              </span>
            </div>

            <p
              className="text-[11px] text-text-muted truncate mt-0.5"
              title={item.desc}
            >
              {item.desc}
            </p>
          </div>
        </div>

        {/* Right: Size + Clean Action Icon */}
        <div
          className="flex items-center gap-3 shrink-0"
          onClick={(e) => e.stopPropagation()}
          onKeyDown={(e) => e.stopPropagation()}
        >
          <span className="text-sm font-semibold font-mono text-text-primary tabular-nums">
            {formatBytes(item.size)}
          </span>

          <Button
            variant="secondary"
            size="icon-sm"
            disabled={isAnyBusy}
            onClick={() => onCleanClick(item.id, item.title)}
            className="hover:border-danger/40 hover:text-danger"
            title={`Clean Up ${item.title}`}
            aria-label={`Clean Up ${item.title}`}
          >
            {isCleaningThis ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Trash2 className="w-3.5 h-3.5" />
            )}
          </Button>
        </div>
      </div>

      {/* Expandable Category Contents Tree — 10 items at a time from backend */}
      <ExpandableTreeDrawer
        isExpanded={isExpanded}
        loading={loadingDetails}
        isEmpty={entries.length === 0}
        emptyMessage="This directory is currently empty."
        hasMore={Boolean(detailsQuery.hasNextPage)}
        isLoadingMore={detailsQuery.isFetchingNextPage}
        remainingCount={remainingCount}
        pageSize={DEFAULT_PAGE_SIZE}
        onLoadMore={() => detailsQuery.fetchNextPage()}
      >
        {entries.map((entry) => (
          <div
            key={entry.path}
            className="group flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg bg-surface/50 hover:bg-surface-hover/70 border border-surface-border/40 hover:border-surface-border/80 transition-colors"
          >
            {entry.isDirectory ? (
              <Folder className="w-3.5 h-3.5 shrink-0 text-accent/80" />
            ) : (
              <File className="w-3.5 h-3.5 shrink-0 text-text-muted" />
            )}

            <span
              className="w-40 shrink-0 text-[11px] font-medium text-text-primary truncate"
              title={entry.name}
            >
              {entry.name}
            </span>

            <span
              className="flex-1 min-w-0 font-mono text-[11px] text-text-muted truncate"
              title={entry.path}
            >
              {entry.path}
            </span>

            <div className="flex items-center gap-2 shrink-0">
              <span className="font-mono text-xs font-medium text-text-primary tabular-nums">
                {formatBytes(entry.size)}
              </span>

              <TreeRowActions
                path={entry.path}
                onCopyPath={onCopyPath}
                onRevealPath={onRevealPath}
                onDelete={() =>
                  onIndividualDelete(entry.path, entry.name, item.id)
                }
                deleteDisabled={isAnyBusy}
                deleteTitle="Delete item permanently"
                deleteAriaLabel={`Delete ${entry.name} permanently`}
              />
            </div>
          </div>
        ))}
      </ExpandableTreeDrawer>
    </Card>
  );
});
