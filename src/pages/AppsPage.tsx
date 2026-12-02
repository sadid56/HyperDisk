import React, { useState, useMemo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { Package, RefreshCw, Search, Trash2, ChevronDown, ChevronRight, ExternalLink, AlertCircle, Lock, ShieldCheck, AlertTriangle, ShieldAlert } from "lucide-react";
import { InstalledApp } from "../types";
import { formatBytes } from "../utils/formatters";
import { Card } from "../components/ui/Card";
import { Button } from "../components/ui/Button";

import { Input } from "../components/ui/Input";
import { Tabs } from "../components/ui/Tabs";
import { AppRemovalDialog, type UninstallModalState } from "../features/apps/AppRemovalDialog";
import { AppsHeaderStatsSkeleton, AppsListSkeleton } from "../features/apps/AppsSkeleton";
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
    const totalLeftovers = apps.reduce((s, a) => s + a.leftoverSize, 0);
    return { installedCount, orphanCount, totalLeftovers };
  }, [apps]);

  const toggleExpand = (path: string) => {
    setExpandedPaths((prev) => ({ ...prev, [path]: !prev[path] }));
  };

  const handleReveal = async (path: string) => {
    try {
      await invoke("reveal_target_item", { targetPath: path });
    } catch (err: any) {
      showToast({ message: "Reveal Failed", description: err?.message || String(err), type: "error" });
    }
  };

  return (
    <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-5'>
        <div className='flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-surface-border pb-4'>
          <div>
            <h2 className='text-lg font-semibold text-text-primary'>Applications & Leftovers</h2>
            <p className='text-xs text-text-secondary mt-0.5'>
              Inspect app sizes, clean associated caches, or remove orphan data from uninstalled apps.
            </p>
          </div>
          {loading ? (
            <AppsHeaderStatsSkeleton />
          ) : (
            apps.length > 0 && (
              <div className='flex items-center gap-2.5 shrink-0'>
                <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                  <span className='text-text-secondary mr-1.5'>Apps:</span>
                  <span className='font-semibold text-text-primary font-mono'>{stats.installedCount}</span>
                </div>
                <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                  <span className='text-text-secondary mr-1.5'>Orphans:</span>
                  <span className='font-semibold text-warning font-mono'>{stats.orphanCount}</span>
                </div>
                <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 text-xs'>
                  <span className='text-text-secondary mr-1.5'>App Data:</span>
                  <span className='font-semibold text-accent font-mono'>{formatBytes(stats.totalLeftovers)}</span>
                </div>
              </div>
            )
          )}
        </div>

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
          <div className='space-y-3'>
            {filteredApps.map((app) => {
              const totalSize = app.appSize + app.leftoverSize;
              const hasLeftovers = app.leftovers.length > 0;
              const isExpanded = Boolean(expandedPaths[app.path]);

              return (
                <Card key={app.path} variant='default' padding='sm' className='space-y-2.5'>
                  <div className='flex items-center justify-between gap-4'>
                    <div className='flex items-center gap-3 min-w-0'>
                      <button
                        type='button'
                        onClick={() => hasLeftovers && toggleExpand(app.path)}
                        disabled={!hasLeftovers}
                        className={`w-9 h-9 rounded-lg border flex items-center justify-center shrink-0 overflow-hidden transition-colors ${
                          app.isOrphan
                            ? "bg-warning/10 border-warning/25 text-warning"
                            : "bg-surface-subtle border-surface-border text-accent"
                        } ${hasLeftovers ? "cursor-pointer hover:border-border-strong" : "cursor-default"}`}
                        title={hasLeftovers ? "Inspect associated data paths" : app.name}
                      >
                        {app.iconDataUrl ? (
                          <img
                            src={app.iconDataUrl}
                            alt={`${app.name} icon`}
                            className='w-7 h-7 object-contain rounded-md'
                            loading='lazy'
                            draggable={false}
                          />
                        ) : (
                          <Package className='w-4.5 h-4.5' />
                        )}
                      </button>

                      <div className='min-w-0'>
                        <div className='flex items-center gap-2 flex-wrap'>
                          <h4 className='text-sm font-semibold text-text-primary truncate'>{app.name}</h4>
                          <span
                            title={app.safetyReason}
                            className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded border text-[9px] font-bold uppercase ${
                              app.safety === "risk"
                                ? "bg-danger/10 border-danger/30 text-danger"
                                : app.safety === "caution"
                                  ? "bg-warning/10 border-warning/25 text-warning"
                                  : "bg-success/10 border-success/25 text-success"
                            }`}
                          >
                            {app.safety === "risk" ? (
                              <ShieldAlert className='w-2.5 h-2.5' />
                            ) : app.safety === "caution" ? (
                              <AlertTriangle className='w-2.5 h-2.5' />
                            ) : (
                              <ShieldCheck className='w-2.5 h-2.5' />
                            )}
                            {app.safety === "risk" ? "Risk" : app.safety === "caution" ? "Caution" : "Safe"}
                          </span>
                          {app.isOrphan ? (
                            <span className='px-1.5 py-0.5 rounded bg-warning/10 border border-warning/25 text-[9px] font-bold text-warning uppercase'>
                              Orphan Leftover
                            </span>
                          ) : (
                            hasLeftovers && (
                              <button
                                type='button'
                                onClick={() => toggleExpand(app.path)}
                                className='inline-flex items-center gap-0.5 text-[10px] font-medium text-text-secondary hover:text-text-primary cursor-pointer'
                              >
                                {isExpanded ? <ChevronDown className='w-3 h-3' /> : <ChevronRight className='w-3 h-3' />}
                                <span>
                                  {app.leftovers.length} data {app.leftovers.length === 1 ? "path" : "paths"} (
                                  {formatBytes(app.leftoverSize)})
                                </span>
                              </button>
                            )
                          )}
                        </div>
                        <p className='text-[10px] text-text-muted font-mono truncate' title={app.path}>
                          {app.bundleId ? `${app.bundleId} · ` : ""}
                          {app.path}
                        </p>
                        {(app.safety !== "safe" || app.isOrphan) && (
                          <p className='text-[10px] text-text-secondary truncate mt-0.5' title={app.safetyReason}>
                            {app.safetyReason}
                          </p>
                        )}
                      </div>
                    </div>

                    <div className='flex items-center gap-2.5 shrink-0'>
                      <div className='text-right mr-1'>
                        <p className='text-sm font-semibold text-text-primary font-mono'>{formatBytes(totalSize)}</p>
                        {!app.isOrphan && app.leftoverSize > 0 && (
                          <p className='text-[10px] text-text-muted font-mono'>
                            App {formatBytes(app.appSize)} + Data {formatBytes(app.leftoverSize)}
                          </p>
                        )}
                      </div>

                      <Button
                        variant='outline'
                        size='icon-sm'
                        onClick={() => handleReveal(app.path)}
                        title='Reveal in File Manager'
                      >
                        <ExternalLink className='w-3.5 h-3.5' />
                      </Button>

                      {!app.isOrphan && hasLeftovers && app.leftoverSize > 0 && (
                        <Button
                          variant='outline'
                          size='sm'
                          onClick={() => {
                            setModalState({ app, mode: "data-only" });
                          }}
                          className='h-8 text-xs'
                        >
                          Clean Data
                        </Button>
                      )}

                      {app.canUninstall || app.isOrphan ? (
                        <Button
                          variant='outline'
                          size='sm'
                          onClick={() => {
                            setModalState({ app, mode: "full" });
                          }}
                          leftIcon={<Trash2 className='w-3.5 h-3.5' />}
                          className='h-8 text-xs border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
                        >
                          {app.isOrphan ? "Trash Leftover" : "Remove app files"}
                        </Button>
                      ) : (
                        <span
                          className='inline-flex items-center gap-1 px-2.5 h-8 rounded-lg bg-surface-subtle border border-surface-border text-[11px] font-medium text-text-muted'
                          title='Protected by OS permissions or System Integrity Protection'
                        >
                          <Lock className='w-3 h-3' />
                          {app.isSystemApp ? "System App" : "Protected"}
                        </span>
                      )}
                    </div>
                  </div>

                  {isExpanded && hasLeftovers && (
                    <div className='pt-2 border-t border-surface-border/60 space-y-1.5 pl-12'>
                      {app.leftovers.map((item) => (
                        <div
                          key={item.path}
                          className='flex items-center justify-between gap-3 text-[11px] bg-surface-subtle px-2.5 py-1.5 rounded-lg border border-surface-border'
                        >
                          <div className='flex items-center gap-2 min-w-0'>
                            <span className='px-1.5 py-0.5 rounded bg-surface border border-surface-border text-[9px] font-semibold text-text-secondary uppercase shrink-0'>
                              {item.kind}
                            </span>
                            <span className='font-mono text-text-secondary truncate' title={item.path}>
                              {item.path}
                            </span>
                          </div>
                          <span className='font-mono text-text-primary font-semibold shrink-0'>
                            {formatBytes(item.size)}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </Card>
              );
            })}
          </div>
        )}
      </div>

      {modalState && <AppRemovalDialog modalState={modalState} onClose={() => setModalState(null)} />}
    </div>
  );
};
