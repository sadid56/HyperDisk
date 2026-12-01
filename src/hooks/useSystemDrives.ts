import { useCallback, useMemo } from 'react';
import { useQuery, useQueries, useQueryClient } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { SystemDrive, UserFolder } from '../types';

interface UseSystemDrivesOptions {
  enabled?: boolean;
  allowProtectedSizes?: boolean;
}

export function useSystemDrives({
  enabled = true,
  allowProtectedSizes = true,
}: UseSystemDrivesOptions = {}) {
  const queryClient = useQueryClient();

  const drivesQuery = useQuery({
    queryKey: ['system-drives'],
    enabled,
    queryFn: () => invoke<SystemDrive[]>('fetch_system_drives'),
  });

  const foldersQuery = useQuery({
    queryKey: ['user-folders'],
    enabled,
    queryFn: () => invoke<UserFolder[]>('fetch_user_folders'),
  });

  const rawFolders = useMemo(() => foldersQuery.data ?? [], [foldersQuery.data]);

  const sizeQueries = useQueries({
    queries: rawFolders.map((folder) => ({
      queryKey: ['folder-size', folder.path],
      enabled: enabled && (allowProtectedSizes || folder.path === '/Applications'),
      queryFn: () => invoke<number>('fetch_folder_size', { path: folder.path }),
      staleTime: 5 * 60_000,
    })),
  });

  const folders = useMemo<UserFolder[]>(() => {
    return rawFolders.map((folder, idx) => ({
      ...folder,
      size: sizeQueries[idx]?.data ?? folder.size,
    }));
  }, [rawFolders, sizeQueries]);

  const refetch = useCallback(async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ['system-drives'] }),
      queryClient.invalidateQueries({ queryKey: ['user-folders'] }),
      queryClient.invalidateQueries({ queryKey: ['folder-size'] }),
    ]);
  }, [queryClient]);

  return {
    drives: drivesQuery.data ?? [],
    folders,
    loading: drivesQuery.isPending,
    refetch,
  };
}
