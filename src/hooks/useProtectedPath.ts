import { useCallback } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';

export function useProtectedPath(path?: string) {
  const queryClient = useQueryClient();

  const { data: isProtected = true, isPending } = useQuery({
    queryKey: ['protected-path', path],
    queryFn: async () => {
      try {
        return await invoke<boolean>('check_is_protected_path', { targetPath: path });
      } catch (err) {
        console.error('Failed to check protected path status:', err);
        throw err;
      }
    },
    enabled: Boolean(path),
    staleTime: Infinity,
  });

  const checkPath = useCallback(
    async (targetPath: string) => {
      return queryClient.fetchQuery({
        queryKey: ['protected-path', targetPath],
        queryFn: () => invoke<boolean>('check_is_protected_path', { targetPath }),
        staleTime: Infinity,
      });
    },
    [queryClient],
  );

  return {
    isProtected,
    loading: Boolean(path) && isPending,
    checkPath,
  };
}
