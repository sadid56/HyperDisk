import { useState, useEffect, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { FileNode, DirectoryEntry } from "../types";

export function useSystemSearch(query: string, isOpen: boolean, hasScanData: boolean) {
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const trimmed = query.trim();
  const canSearch = !hasScanData && isOpen && trimmed.length > 0;

  useEffect(() => {
    if (!canSearch) {
      setDebouncedQuery("");
      return;
    }
    const timer = setTimeout(() => {
      setDebouncedQuery(trimmed);
    }, 350);
    return () => clearTimeout(timer);
  }, [trimmed, canSearch]);

  const searchQuery = useQuery({
    queryKey: ["system-search", debouncedQuery],
    queryFn: () => invoke<DirectoryEntry[]>("search_system", { query: debouncedQuery }),
    enabled: canSearch && debouncedQuery.length > 0,
    staleTime: 30_000,
  });

  const systemResults = useMemo<FileNode[]>(() => {
    if (!canSearch || !searchQuery.data) return [];
    return searchQuery.data.map((entry, idx) => ({
      id: idx + 99000,
      name: entry.name,
      path: entry.path,
      size: entry.size,
      isDirectory: entry.isDirectory,
      parentId: null,
      childIds: [],
    }));
  }, [canSearch, searchQuery.data]);

  const searchingSystem = canSearch && (debouncedQuery !== trimmed || searchQuery.isFetching);

  return { systemResults, searchingSystem };
}
