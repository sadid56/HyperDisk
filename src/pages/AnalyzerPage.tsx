import React, { useState, useMemo, useCallback } from "react";
import { Eye, EyeOff } from "lucide-react";
import { StorageOverview } from "../features/analyzer/StorageOverview";
import { SunburstChart } from "../features/analyzer/SunburstChart";
import { FileList } from "../features/analyzer/FileList";
import { FocusCard } from "../components/common/FocusCard";
import { Button } from "../components/ui/Button";
import { FileNode } from "../types";

interface AnalyzerPageProps {
  flatNodes: FileNode[];
  currentId: number | null;
  breadcrumbIds: number[];
  hoveredNode: FileNode | null;
  selectedNode: FileNode | null;
  activeNode: FileNode | null;
  searchQuery: string;
  isScanning: boolean;
  isPaused: boolean;
  isLoadingFolder: boolean;
  scanCount: number;
  scanStatusPath: string;
  onHoverNode: (node: FileNode | null) => void;
  onSelectNode: (node: FileNode | null) => void;
  onNavigate: (id: number) => void;
  onContextMenu: (e: React.MouseEvent, node: FileNode) => void;
  onBackToOrigin: () => void;
  onPauseScan: () => void;
  onResumeScan: () => void;
}

export const AnalyzerPage: React.FC<AnalyzerPageProps> = React.memo(
  ({
    flatNodes,
    currentId,
    breadcrumbIds,
    hoveredNode,
    selectedNode,
    activeNode,
    searchQuery,
    isScanning,
    isPaused,
    scanCount: _scanCount,
    isLoadingFolder,
    onHoverNode,
    onSelectNode,
    onNavigate,
    onContextMenu,
    onBackToOrigin,
    onPauseScan,
    onResumeScan,
  }) => {
    const [showHidden, setShowHidden] = useState<boolean>(() => {
      return localStorage.getItem("hyperdisk_show_hidden") !== "false";
    });

    const toggleHidden = useCallback(() => {
      setShowHidden((prev) => {
        const next = !prev;
        localStorage.setItem("hyperdisk_show_hidden", String(next));
        return next;
      });
    }, []);

    const hiddenDotCount = useMemo(() => {
      if (!activeNode || !Array.isArray(activeNode.childIds)) return 0;

      let dotCount = 0;
      for (const id of activeNode.childIds) {
        const node = flatNodes[id];
        if (node && node.name.startsWith(".")) dotCount++;
      }
      return dotCount;
    }, [activeNode, flatNodes]);

    return (
      <div className='flex-1 flex flex-col min-h-0 animate-in fade-in duration-150'>
        <StorageOverview
          activeNode={activeNode}
          flatNodes={flatNodes}
          breadcrumbIds={breadcrumbIds}
          totalItems={activeNode?.childIds?.length || 0}
          isScanning={isScanning}
          isPaused={isPaused}
          onNavigate={onNavigate}
          onBackToOrigin={onBackToOrigin}
          onPauseScan={onPauseScan}
          onResumeScan={onResumeScan}
        />

        <div className='flex-1 grid grid-cols-1 md:grid-cols-12 min-h-0 border-b border-surface-border'>
          <div className='md:col-span-6 lg:col-span-7 bg-surface/20 border-r border-surface-border flex flex-col items-center justify-center min-h-75 relative'>
            <SunburstChart
              flatNodes={flatNodes}
              currentId={currentId}
              hoveredNode={hoveredNode}
              isScanning={(isScanning && !isPaused) || isLoadingFolder}
              onHoverNode={onHoverNode}
              onNavigate={onNavigate}
            />
          </div>

          <div className='md:col-span-6 lg:col-span-5 flex flex-col bg-surface/30 min-h-75'>
            <div className='px-4 py-2 bg-surface/60 border-b border-surface-border text-[11px] font-bold text-text-muted uppercase tracking-wider flex items-center justify-between gap-2'>
              <div className='flex items-center gap-2'>
                <span>Contents</span>
                {hiddenDotCount > 0 && (
                  <Button
                    variant='outline'
                    size='xs'
                    onClick={toggleHidden}
                    title={showHidden ? "Hide dot-files (like .DS_Store)" : "Show hidden dot-files"}
                    leftIcon={showHidden ? <Eye className='w-3 h-3' /> : <EyeOff className='w-3 h-3' />}
                    className={`normal-case tracking-normal ${
                      showHidden ? "" : "bg-accent-soft border-accent/25 text-accent hover:bg-accent-soft/80"
                    }`}
                  >
                    {showHidden ? `Hide .files (${hiddenDotCount})` : `${hiddenDotCount} hidden`}
                  </Button>
                )}
              </div>
              <span>Size</span>
            </div>

            <FileList
              activeNode={activeNode}
              flatNodes={flatNodes}
              searchQuery={searchQuery}
              isScanning={(isScanning && !isPaused) || isLoadingFolder}
              showHidden={showHidden}
              hoveredNode={hoveredNode}
              selectedNode={selectedNode}
              onHoverNode={onHoverNode}
              onSelectNode={onSelectNode}
              onNavigate={onNavigate}
              onContextMenu={onContextMenu}
            />
          </div>
        </div>

        <FocusCard node={hoveredNode || selectedNode || activeNode} flatNodes={flatNodes} />
      </div>
    );
  },
);
