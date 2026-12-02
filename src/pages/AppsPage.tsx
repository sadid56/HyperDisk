import React, { useState, useMemo, useCallback } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Search, AlertCircle, ChevronsUpDown, ChevronsDownUp } from "lucide-react";
import { InstalledApp } from "../types";
import { Button } from "../components/ui/Button";

import { Input } from "../components/ui/Input";
import { Tabs } from "../components/ui/Tabs";
import { AppRemovalDialog, type UninstallModalState } from "../features/apps/AppRemovalDialog";
import { AppRowCard } from "../features/apps/AppRowCard";
import { AppsListSkeleton } from "../features/apps/AppsSkeleton";
import { showToast } from "../providers/ToastProvider";

type AppFilter = "all" | "installed" | "orphans";

export const AppsPage: React.FC = () => {
  const queryClient = useQueryClient();
  const [searchTerm, setSearchTerm] = useState<string>("");
  const [filter, setFilter] = useState<AppFilter>("all");
  const [expandedPaths, setExpandedPaths] = useState<Record<string, boolean>>({});
  const [modalState, setModalState] = useState<UninstallModalState | null>(null);

  const appsQuery = useQuery({
    queryKey: ["installed-apps"],
    queryFn: () => invoke<InstalledApp[]>("fetch_installed_apps"),
    staleTime: 5 * 60_000,
  });

  const apps = useMemo(() => appsQuery.data ?? [], [appsQuery.data]);
  const loading = appsQuery.isPending || appsQuery.isFetching;

  const filteredApps = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    return apps.filter((app) => {
      if (filter === "installed" && app.isOrphan) return false;
      if (filter === "orphans" && !app.isOrphan) return false;
      if (q) {
        const hitName = app.name.toLowerCase().includes(q);
        const hitBid = app.bundleId.toLowerCase().includes(q);
        const hitPath = app.path.toLowerCase().includes(q);
        if (!hitName && !hitBid && !hitPath) return false;
      }
      return true;
    });
  }, [apps, filter, searchTerm]);

  const stats = useMemo(() => {
    const installedCount = apps.filter((a) => !a.isOrphan).length;
    const orphanCount = apps.filter((a) => a.isOrphan).length;
    return { installedCount, orphanCount };
  }, [apps]);

  const allExpanded =
    filteredApps.length > 0 && filteredApps.every((a) => Boolean(expandedPaths[a.path]));

  const toggleExpand = useCallback((path: string) => {
    setExpandedPaths((prev) => (prev[path] ? {} : { [path]: true }));
  }, []);

  const toggleExpandAll = useCallback(() => {
    if (allExpanded) {
      setExpandedPaths({});
    } else {
      const next: Record<string, boolean> = {};
      for (const app of filteredApps) {
        next[app.path] = true;
      }
      setExpandedPaths(next);
    }
  }, [allExpanded, filteredApps]);

  const handleReveal = useCallback(async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({ message: "Reveal Failed", description: err?.message || String(err), type: "error" });
    }
  }, []);

  const handleCopyPath = useCallback((path: string) => {
    navigator.clipboard.writeText(path);
    showToast({ message: "Copied", description: path, type: "success" });
  }, []);

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        {/* Search + Filters */}
        <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-border bg-surface p-3.5'>
          <Input
            type='text'
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            placeholder='Search app name or bundle ID...'
            leftIcon={<Search className='w-3.5 h-3.5' />}
            surface='subtle'
            containerClassName='flex-1 min-w-56 max-w-xs'
          />

          <div className='flex items-center gap-2'>
            <Tabs
              items={[
                { id: "all", label: `All (${apps.length})` },
                { id: "installed", label: `Installed (${stats.installedCount})` },
                { id: "orphans", label: `Orphan Leftovers (${stats.orphanCount})` },
              ]}
              value={filter}
              onChange={(val) => setFilter(val as AppFilter)}
              surface='subtle'
            />

            {filteredApps.length > 0 && !loading && (
              <Button
                variant='outline'
                size='sm'
                onClick={toggleExpandAll}
                leftIcon={
                  allExpanded ? <ChevronsDownUp className='w-3.5 h-3.5' /> : <ChevronsUpDown className='w-3.5 h-3.5' />
                }
                title={allExpanded ? "Collapse all apps" : "Expand all linked paths"}
                className='h-8 text-xs'
              >
                {allExpanded ? "Collapse All" : "Expand All"}
              </Button>
            )}

            <Button
              variant='outline'
              size='icon-sm'
              onClick={() => queryClient.invalidateQueries({ queryKey: ["installed-apps"] })}
              disabled={loading}
              title='Rescan applications'
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </div>

        {loading ? (
          <AppsListSkeleton />
        ) : filteredApps.length === 0 ? (
          <div className='rounded-xl border border-dashed border-surface-border p-12 flex flex-col items-center justify-center gap-2.5 bg-surface'>
            <AlertCircle className='w-7 h-7 text-text-muted' />
            <p className='text-xs font-medium text-text-secondary text-center'>
              No applications or leftover entries match your current filter.
            </p>
          </div>
        ) : (
          <div className='space-y-2.5'>
            {filteredApps.map((app) => (
              <AppRowCard
                key={app.path}
                app={app}
                isExpanded={Boolean(expandedPaths[app.path])}
                onToggleExpand={toggleExpand}
                onReveal={handleReveal}
                onCopyPath={handleCopyPath}
                onOpenRemoveModal={setModalState}
              />
            ))}
          </div>
        )}
      </div>

      {modalState && <AppRemovalDialog modalState={modalState} onClose={() => setModalState(null)} />}
    </div>
  );
};
