import { useCallback } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { isMacPlatform } from '../utils/pathUtils';

export function useFullDiskAccess() {
  const isMac = isMacPlatform();

  const fdaQuery = useQuery({
    queryKey: ['full-disk-access'],
    enabled: isMac,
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
    if (!isMac) return true;
    const res = await fdaQuery.refetch();
    return res.data ?? false;
  }, [fdaQuery, isMac]);

  const requestFDA = useCallback(async () => {
    await requestMutation.mutateAsync();
  }, [requestMutation]);

  return {
    hasFDA: isMac ? (fdaQuery.data ?? false) : true,
    isChecking: isMac && fdaQuery.isPending,
    checkFDA,
    requestFDA,
    loading: requestMutation.isPending,
  };
}
