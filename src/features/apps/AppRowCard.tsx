import React, { useMemo } from "react";
import {
  Package,
  Folder,
  Eraser,
  Trash2,
  ChevronDown,
  Lock,
  ShieldCheck,
  AlertTriangle,
  ShieldAlert,
} from "lucide-react";
import { InstalledApp } from "../../types";
import { formatBytes } from "../../utils/formatters";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";
import {
  ExpandableTreeDrawer,
  TreeRowActions,
} from "../../components/common/ExpandableTreeDrawer";
import {
  DEFAULT_PAGE_SIZE,
  usePaginatedItems,
} from "../../hooks/usePaginatedItems";
import { UninstallModalState } from "./AppRemovalDialog";

interface AppRowCardProps {
  app: InstalledApp;
  isExpanded: boolean;
  onToggleExpand: (path: string) => void;
  onReveal: (path: string) => void;
  onCopyPath: (path: string) => void;
  onOpenRemoveModal: (state: UninstallModalState) => void;
}

export const AppRowCard = React.memo(function AppRowCard({
  app,
  isExpanded,
  onToggleExpand,
  onReveal,
  onCopyPath,
  onOpenRemoveModal,
}: AppRowCardProps) {
  const totalSize = app.appSize + app.leftoverSize;
  const hasLeftovers = app.leftovers.length > 0;
  const linkedCount = app.isOrphan
    ? app.leftovers.length
    : 1 + app.leftovers.length;

  const linkedItems = useMemo(() => {
    const sortedLeftovers = [...app.leftovers].sort((a, b) => b.size - a.size);
    if (app.isOrphan) return sortedLeftovers;
    return [
      { path: app.path, kind: "App Bundle", size: app.appSize },
      ...sortedLeftovers,
    ];
  }, [app.isOrphan, app.path, app.appSize, app.leftovers]);

  const {
    visibleItems,
    hasMore,
    remainingCount,
    loadMore,
  } = usePaginatedItems(linkedItems, DEFAULT_PAGE_SIZE, isExpanded);

  const handleRowKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onToggleExpand(app.path);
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
      {/* Header Row — entire row toggles the path tree */}
      <div
        role="button"
        tabIndex={0}
        aria-expanded={isExpanded}
        onClick={() => onToggleExpand(app.path)}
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
            className={`w-9 h-9 rounded-lg flex items-center justify-center border shrink-0 overflow-hidden ${
              app.iconDataUrl
                ? "bg-surface border-surface-border"
                : app.isOrphan
                ? "bg-warning/10 text-warning border-warning/25"
                : app.safety === "risk"
                ? "bg-danger/10 text-danger border-danger/25"
                : "bg-accent/10 text-accent border-accent/20"
            }`}
          >
            {app.iconDataUrl ? (
              <img
                src={app.iconDataUrl}
                alt={app.name}
                className="w-7 h-7 object-contain"
                loading="lazy"
              />
            ) : (
              <Package className="w-4 h-4" />
            )}
          </div>

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <h4 className="text-sm font-semibold text-text-primary truncate max-w-[260px]">
                {app.name}
              </h4>

              {app.safety === "risk" ? (
                <span
                  className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium bg-danger/10 text-danger border border-danger/25"
                  title={app.safetyReason}
                >
                  <ShieldAlert className="w-2.5 h-2.5" />
                  Risk
                </span>
              ) : app.safety === "caution" ? (
                <span
                  className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium bg-warning/10 text-warning border border-warning/25"
                  title={app.safetyReason}
                >
                  <AlertTriangle className="w-2.5 h-2.5" />
                  Caution
                </span>
              ) : (
                <span
                  className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium bg-success/10 text-success border border-success/25"
                  title={app.safetyReason}
                >
                  <ShieldCheck className="w-2.5 h-2.5" />
                  Safe
                </span>
              )}

              {app.isOrphan && (
                <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-warning/10 text-warning border border-warning/25">
                  Orphan
                </span>
              )}
            </div>

            <p
              className="text-[11px] text-text-muted font-mono truncate mt-0.5"
              title={`${app.bundleId ? `${app.bundleId} · ` : ""}${app.path}`}
            >
              {app.bundleId ? `${app.bundleId} · ` : ""}
              {app.path}
              {!app.isOrphan && linkedCount > 1
                ? ` · ${linkedCount} paths`
                : ""}
            </p>
          </div>
        </div>

        {/* Right: Size Breakdown + Icon Action Buttons */}
        <div
          className="flex items-center gap-3 shrink-0"
          onClick={(e) => e.stopPropagation()}
          onKeyDown={(e) => e.stopPropagation()}
        >
          <div className="text-right">
            <div className="text-sm font-semibold font-mono text-text-primary tabular-nums">
              {formatBytes(totalSize)}
            </div>
            {hasLeftovers && !app.isOrphan && (
              <div className="text-[10px] font-mono text-text-muted tabular-nums">
                App {formatBytes(app.appSize)} + Data{" "}
                {formatBytes(app.leftoverSize)}
              </div>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            {hasLeftovers && !app.isOrphan && app.safety !== "risk" && (
              <Button
                variant="secondary"
                size="icon-sm"
                onClick={() => onOpenRemoveModal({ app, mode: "data-only" })}
                title="Clean Data — remove only linked data/caches while keeping the app"
                aria-label={`Clean Data for ${app.name}`}
              >
                <Eraser className="w-3.5 h-3.5" />
              </Button>
            )}

            {app.safety === "risk" ? (
              <span
                className="inline-flex items-center justify-center w-8 h-8 rounded-lg bg-surface border border-surface-border text-text-muted"
                title={app.safetyReason}
                aria-label={app.isSystemApp ? "System App" : "Protected"}
              >
                <Lock className="w-3.5 h-3.5" />
              </span>
            ) : (
              <Button
                variant="secondary"
                size="icon-sm"
                onClick={() => onOpenRemoveModal({ app, mode: "full" })}
                className="hover:border-danger/40 hover:text-danger"
                title={
                  app.isOrphan
                    ? "Trash Leftover — move orphaned leftover folders to Trash"
                    : "Remove — move application and all linked files to Trash"
                }
                aria-label={
                  app.isOrphan
                    ? `Trash Leftover ${app.name}`
                    : `Remove ${app.name}`
                }
              >
                <Trash2 className="w-3.5 h-3.5" />
              </Button>
            )}
          </div>
        </div>
      </div>

      {/* Expandable Linked Paths Tree — 10 items at a time */}
      <ExpandableTreeDrawer
        isExpanded={isExpanded}
        isEmpty={linkedItems.length === 0}
        emptyMessage="No linked paths found."
        hasMore={hasMore}
        remainingCount={remainingCount}
        pageSize={DEFAULT_PAGE_SIZE}
        onLoadMore={loadMore}
      >
        {visibleItems.map((item) => (
          <div
            key={item.path}
            className="group flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg bg-surface/50 hover:bg-surface-hover/70 border border-surface-border/40 hover:border-surface-border/80 transition-colors"
          >
            {item.kind === "App Bundle" ? (
              <Package className="w-3.5 h-3.5 shrink-0 text-accent/80" />
            ) : (
              <Folder className="w-3.5 h-3.5 shrink-0 text-text-muted" />
            )}

            <span className="w-24 shrink-0 px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border/70 text-[10px] font-medium text-text-secondary text-center truncate">
              {item.kind}
            </span>

            <span
              className="flex-1 min-w-0 font-mono text-[11px] text-text-secondary/90 truncate"
              title={item.path}
            >
              {item.path}
            </span>

            <div className="flex items-center gap-2 shrink-0">
              <span className="font-mono text-xs font-medium text-text-primary tabular-nums">
                {formatBytes(item.size)}
              </span>

              <TreeRowActions
                path={item.path}
                onCopyPath={onCopyPath}
                onRevealPath={onReveal}
              />
            </div>
          </div>
        ))}
      </ExpandableTreeDrawer>
    </Card>
  );
});
