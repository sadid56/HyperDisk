import { useCallback } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';

export function useFullDiskAccess() {
  const fdaQuery = useQuery({
    queryKey: ['full-disk-access'],
    queryFn: async () => {
      try {
        return await invoke<boolean>('check_full_disk_access');
      } catch (err) {
        console.error('Failed to check FDA permission:', err);
        return true;
      }
    },
    staleTime: 30_000,
  });

  const requestMutation = useMutation({
    mutationFn: () => invoke('request_full_disk_access'),
    onError: (err) => {
      console.error('Failed to request FDA access:', err);
    },
  });

  const checkFDA = useCallback(async () => {
    const res = await fdaQuery.refetch();
    return res.data ?? true;
  }, [fdaQuery]);

  const requestFDA = useCallback(async () => {
    await requestMutation.mutateAsync();
  }, [requestMutation]);

  return {
    hasFDA: fdaQuery.data ?? true,
    checkFDA,
    requestFDA,
    loading: requestMutation.isPending,
  };
}
