import { useState, useEffect, useMemo, useCallback } from "react";

export const DEFAULT_PAGE_SIZE = 10;

/**
 * Slices a list into incremental 10-item chunks with a reset key
 * (such as search filter or collapse state).
 */
export function usePaginatedItems<T>(
  items: readonly T[],
  pageSize: number = DEFAULT_PAGE_SIZE,
  resetKey?: unknown,
) {
  const [visibleCount, setVisibleCount] = useState<number>(pageSize);

  useEffect(() => {
    setVisibleCount(pageSize);
  }, [pageSize, resetKey]);

  const visibleItems = useMemo(
    () => items.slice(0, visibleCount),
    [items, visibleCount],
  );

  const remainingCount = Math.max(0, items.length - visibleItems.length);
  const hasMore = remainingCount > 0;

  const loadMore = useCallback(() => {
    setVisibleCount((prev) => prev + pageSize);
  }, [pageSize]);

  return {
    visibleItems,
    totalCount: items.length,
    remainingCount,
    hasMore,
    loadMore,
  };
}
