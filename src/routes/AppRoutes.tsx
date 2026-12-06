import React, { Suspense, lazy } from 'react';
import { Routes, Route, useLocation, useNavigate } from "react-router-dom";
import { PieChart, FolderOpen } from "lucide-react";
import { DashboardPage } from '../pages/DashboardPage';

const AnalyzerPage = lazy(() => import('../pages/AnalyzerPage').then((m) => ({ default: m.AnalyzerPage })));
const SettingsPage = lazy(() => import('../pages/SettingsPage').then((m) => ({ default: m.SettingsPage })));
const VolumesPage = lazy(() => import('../pages/VolumesPage').then((m) => ({ default: m.VolumesPage })));
const FoldersPage = lazy(() => import('../pages/FoldersPage').then((m) => ({ default: m.FoldersPage })));
const LargeFilesPage = lazy(() => import('../pages/LargeFilesPage').then((m) => ({ default: m.LargeFilesPage })));
const DuplicatesPage = lazy(() => import('../pages/DuplicatesPage').then((m) => ({ default: m.DuplicatesPage })));
const AppsPage = lazy(() => import('../pages/AppsPage').then((m) => ({ default: m.AppsPage })));
const CleanupPage = lazy(() => import('../pages/CleanupPage').then((m) => ({ default: m.CleanupPage })));


import { Button } from "../components/ui/Button";
import { FileNode, SystemDrive, UserFolder, LargeFile, CleanupSuggestion, DuplicateGroup } from '../types';

interface AppRoutesProps {
  isScanning: boolean;
  isPaused: boolean;
  isLoadingFolder: boolean;
  toolError: boolean;
  hasScanData: boolean;
  scanCount: number;
  scanStatusPath: string;
  flatNodes: FileNode[];
  currentId: number | null;
  breadcrumbIds: number[];
  hoveredNode: FileNode | null;
  selectedNode: FileNode | null;
  activeNode: FileNode | null;
  searchQuery: string;
  onHoverNode: (node: FileNode | null) => void;
  onSelectNode: (node: FileNode | null) => void;
  onNavigate: (id: number) => void;
  onContextMenu: (e: React.MouseEvent, node: FileNode) => void;
  onScanPath: (path: string) => void;
  onPauseScan: () => void;
  onResumeScan: () => void;
  onSelectFolder: () => void;
  updater: any;
  drives: SystemDrive[];
  folders: UserFolder[];
  drivesLoading: boolean;
  largeFiles: LargeFile[];
  cleanupSuggestions: CleanupSuggestion[];
  duplicateGroups: DuplicateGroup[];
  largeFilesTarget: string | null;
  largeFilesMinMb: number;
  duplicatesTarget: string | null;
  largeFilesLoading: boolean;
  cleanupLoading: boolean;
  duplicatesLoading: boolean;
  onRefreshLargeFiles: (targetPath?: string | null, minSizeMb?: number) => void;
  onRefreshDuplicates: (targetPath?: string | null) => void;
  onRefreshCleanup: () => void;
  onBackToOrigin: () => void;
}

export const AppRoutes: React.FC<AppRoutesProps> = ({
  isScanning,
  isPaused,
  hasScanData,
  isLoadingFolder,
  toolError,
  scanCount,
  scanStatusPath,
  flatNodes,
  currentId,
  breadcrumbIds,
  hoveredNode,
  selectedNode,
  activeNode,
  searchQuery,
  onHoverNode,
  onSelectNode,
  onNavigate,
  onContextMenu,
  onScanPath,
  onPauseScan,
  onResumeScan,
  onSelectFolder,
  onBackToOrigin,
  updater,
  drives,
  folders,
  drivesLoading,
  largeFiles,
  cleanupSuggestions,
  duplicateGroups,
  largeFilesTarget,
  largeFilesMinMb,
  duplicatesTarget,
  largeFilesLoading,
  cleanupLoading,
  duplicatesLoading,
  onRefreshLargeFiles,
  onRefreshDuplicates,
  onRefreshCleanup,
}) => {
  const navigate = useNavigate();
  const { pathname } = useLocation();

  if (toolError) {
    const retry = () => {
      if (pathname === "/large-files") void onRefreshLargeFiles();
      else if (pathname === "/duplicates") void onRefreshDuplicates();
      else void onRefreshCleanup();
    };
    return <section role="alert" className="p-6 space-y-3"><p>Could not read scan results. Check folder access and retry.</p><Button onClick={retry}>Retry</Button></section>;
  }

  return (
    <Suspense fallback={<div className='flex-1 bg-background' />}>
      <Routes>
      <Route
        path='/'
        element={
            <DashboardPage
              drives={drives}
              drivesLoading={drivesLoading}
              folders={folders}
              onScanPath={onScanPath}
              onSelectFolder={onSelectFolder}
              onNavigateTab={(tab) => navigate(`/${tab === "overview" ? "" : tab}`)}
            />
        }
      />
      <Route
        path='/analyzer'
        element={
          hasScanData || isScanning ? (
            <AnalyzerPage
              isLoadingFolder={isLoadingFolder}
              flatNodes={flatNodes}
              currentId={currentId}
              breadcrumbIds={breadcrumbIds}
              hoveredNode={hoveredNode}
              selectedNode={selectedNode}
              activeNode={activeNode}
              searchQuery={searchQuery}
              isScanning={isScanning}
              isPaused={isPaused}
              scanCount={scanCount}
              scanStatusPath={scanStatusPath}
              onHoverNode={onHoverNode}
              onSelectNode={onSelectNode}
              onNavigate={onNavigate}
              onContextMenu={onContextMenu}
              onBackToOrigin={onBackToOrigin}
              onPauseScan={onPauseScan}
              onResumeScan={onResumeScan}
            />
          ) : (
            <div className='flex-1 flex flex-col items-center justify-center p-8 text-center space-y-5 max-w-sm mx-auto my-auto select-none animate-in fade-in duration-200'>
              <button
                type='button'
                onClick={onSelectFolder}
                className='group relative w-32 h-32 rounded-full bg-surface border border-surface-border hover:border-border-strong flex flex-col items-center justify-center gap-1.5 transition-colors cursor-pointer'
              >
                <svg viewBox='0 0 100 100' className='absolute inset-0 w-full h-full pointer-events-none'>
                  <circle
                    cx='50'
                    cy='50'
                    r='44'
                    fill='transparent'
                    stroke='var(--track-color)'
                    strokeWidth='2'
                    strokeDasharray='5 5'
                  />
                </svg>
                <PieChart className='w-6 h-6 text-accent group-hover:scale-105 transition-transform' />
                <span className='text-[10px] font-medium text-text-secondary uppercase tracking-wider'>
                  Analyze
                </span>
              </button>

              <div className='space-y-1.5'>
                <h2 className='text-base font-semibold text-text-primary'>No Active Scan</h2>
                <p className='text-xs text-text-secondary leading-relaxed'>
                  Select a folder to visualize storage hierarchy and inspect large directories.
                </p>
              </div>

              <Button
                variant='primary'
                size='sm'
                onClick={onSelectFolder}
                leftIcon={<FolderOpen className='w-3.5 h-3.5' />}
                className='bg-accent-emphasis hover:opacity-90 text-white border-none'
              >
                Choose Folder
              </Button>
            </div>
          )
        }
      />
      <Route
        path='/volumes'
        element={<VolumesPage drives={drives} isScanning={isScanning} onScanPath={onScanPath} flatNodes={flatNodes} />}
      />
      <Route
        path='/folders'
        element={<FoldersPage folders={folders} isScanning={isScanning} onScanPath={onScanPath} />}
      />
      <Route
        path='/large-files'
        element={
          <LargeFilesPage
            largeFiles={largeFiles}
            targetPath={largeFilesTarget}
            minSizeMb={largeFilesMinMb}
            loading={largeFilesLoading}
            onRefresh={onRefreshLargeFiles}
          />
        }
      />
      <Route
        path='/duplicates'
        element={
          <DuplicatesPage
            duplicateGroups={duplicateGroups}
            targetPath={duplicatesTarget}
            loading={duplicatesLoading}
            onRefresh={onRefreshDuplicates}
          />
        }
      />
      <Route
        path='/apps'
        element={<AppsPage />}
      />
      <Route path='/cleanup' element={<CleanupPage cleanupSuggestions={cleanupSuggestions} loading={cleanupLoading} onRefresh={onRefreshCleanup} />} />
      <Route
        path='/settings'
        element={
          <SettingsPage
            onBackToAnalyzer={() => {
              if (hasScanData) navigate("/analyzer");
              else navigate("/");
            }}
            updater={updater}
          />
        }
      />
      </Routes>
    </Suspense>
  );
};
