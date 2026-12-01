import { useState, useCallback } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { LargeFile, CleanupSuggestion, DuplicateGroup } from '../types';

export function useToolsData(route: string) {
  const queryClient = useQueryClient();
  const [largeFilesTarget, setLargeFilesTarget] = useState<string | null>(null);
  const [largeFilesMinMb, setLargeFilesMinMb] = useState<number>(50);
  const [duplicatesTarget, setDuplicatesTarget] = useState<string | null>(null);

  const largeFilesQuery = useQuery({
    enabled: route === '/large-files',
    queryKey: ['large-files', largeFilesTarget, largeFilesMinMb],
    queryFn: () =>
      invoke<LargeFile[]>('fetch_large_files', {
        targetPath: largeFilesTarget ?? null,
        minSizeBytes: largeFilesMinMb * 1_000_000,
      }),
    staleTime: 2 * 60_000,
  });

  const cleanupQuery = useQuery({
    enabled: route === '/cleanup',
    queryKey: ['cleanup-suggestions'],
    queryFn: () => invoke<CleanupSuggestion[]>('fetch_cleanup_suggestions'),
    staleTime: 30_000,
  });

  const duplicatesQuery = useQuery({
    enabled: route === '/duplicates',
    queryKey: ['duplicate-files', duplicatesTarget],
    queryFn: () =>
      invoke<DuplicateGroup[]>('fetch_duplicate_files', {
        targetPath: duplicatesTarget ?? null,
      }),
    staleTime: 2 * 60_000,
  });

  const refetchCleanup = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: ['cleanup-suggestions'] });
  }, [queryClient]);

  const refetchLargeFiles = useCallback(
    async (targetPath: string | null = largeFilesTarget, minSizeMb: number = largeFilesMinMb) => {
      const sameParams = targetPath === largeFilesTarget && minSizeMb === largeFilesMinMb;
      setLargeFilesTarget(targetPath);
      setLargeFilesMinMb(minSizeMb);
      if (sameParams) {
        await queryClient.invalidateQueries({ queryKey: ['large-files', targetPath, minSizeMb] });
      }
    },
    [largeFilesTarget, largeFilesMinMb, queryClient],
  );

  const refetchDuplicates = useCallback(
    async (targetPath: string | null = duplicatesTarget) => {
      const sameTarget = targetPath === duplicatesTarget;
      setDuplicatesTarget(targetPath);
      if (sameTarget) {
        await queryClient.invalidateQueries({ queryKey: ['duplicate-files', targetPath] });
      }
    },
    [duplicatesTarget, queryClient],
  );

  const refetchTools = useCallback(async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ['large-files'] }),
      queryClient.invalidateQueries({ queryKey: ['cleanup-suggestions'] }),
      queryClient.invalidateQueries({ queryKey: ['duplicate-files'] }),
    ]);
  }, [queryClient]);

  return {
    toolError: (route === '/large-files' && largeFilesQuery.isError)
      || (route === '/duplicates' && duplicatesQuery.isError)
      || (route === '/cleanup' && cleanupQuery.isError),
    largeFiles: largeFilesQuery.data ?? [],
    cleanupSuggestions: cleanupQuery.data ?? [],
    duplicateGroups: duplicatesQuery.data ?? [],
    largeFilesTarget,
    largeFilesMinMb,
    duplicatesTarget,
    largeFilesLoading: largeFilesQuery.isPending || largeFilesQuery.isFetching,
    cleanupLoading: cleanupQuery.isPending,
    duplicatesLoading: duplicatesQuery.isPending || duplicatesQuery.isFetching,
    refetchTools,
    refetchLargeFiles,
    refetchDuplicates,
    refetchCleanup,
  };
}
