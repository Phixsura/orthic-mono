/**
 * useQueryManagement Hook
 *
 * Encapsulates query CRUD operations for the Metrics Explorer.
 */

import { useMemo, useCallback } from 'react';
import type { Query, PanelConfig } from '@/types/metricsExplorer';
import { getNextRefId, createDefaultQuery } from '../utils/queryUtils';

interface UseQueryManagementReturn {
  queries: Query[];
  visibleQueries: Query[];
  addQuery: () => void;
  updateQuery: (queryId: string, updates: Partial<Query>) => void;
  removeQuery: (queryId: string) => void;
  duplicateQuery: (queryId: string) => void;
  toggleQueryVisibility: (queryId: string) => void;
  toggleQueryCollapse: (queryId: string) => void;
}

export function useQueryManagement(
  panelConfig: PanelConfig,
  setPanelConfig: React.Dispatch<React.SetStateAction<PanelConfig>>
): UseQueryManagementReturn {
  const queries = panelConfig.queries;

  const visibleQueries = useMemo(() => {
    return queries.filter((q) => q.visible);
  }, [queries]);

  const addQuery = useCallback(() => {
    const refId = getNextRefId(queries);
    setPanelConfig((prev) => ({
      ...prev,
      queries: [...prev.queries, createDefaultQuery(refId)],
    }));
  }, [queries, setPanelConfig]);

  const updateQuery = useCallback(
    (queryId: string, updates: Partial<Query>) => {
      setPanelConfig((prev) => ({
        ...prev,
        queries: prev.queries.map((q) => (q.id === queryId ? { ...q, ...updates } : q)),
      }));
    },
    [setPanelConfig]
  );

  const removeQuery = useCallback(
    (queryId: string) => {
      setPanelConfig((prev) => ({
        ...prev,
        queries: prev.queries.filter((q) => q.id !== queryId),
      }));
    },
    [setPanelConfig]
  );

  const duplicateQuery = useCallback(
    (queryId: string) => {
      setPanelConfig((prev) => {
        const queryToDuplicate = prev.queries.find((q) => q.id === queryId);
        if (!queryToDuplicate) return prev;

        const refId = getNextRefId(prev.queries);
        const newQuery: Query = {
          ...queryToDuplicate,
          id: `query-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
          refId,
          collapsed: false,
        };

        return {
          ...prev,
          queries: [...prev.queries, newQuery],
        };
      });
    },
    [setPanelConfig]
  );

  const toggleQueryVisibility = useCallback(
    (queryId: string) => {
      setPanelConfig((prev) => ({
        ...prev,
        queries: prev.queries.map((q) => (q.id === queryId ? { ...q, visible: !q.visible } : q)),
      }));
    },
    [setPanelConfig]
  );

  const toggleQueryCollapse = useCallback(
    (queryId: string) => {
      setPanelConfig((prev) => ({
        ...prev,
        queries: prev.queries.map((q) => (q.id === queryId ? { ...q, collapsed: !q.collapsed } : q)),
      }));
    },
    [setPanelConfig]
  );

  return {
    queries,
    visibleQueries,
    addQuery,
    updateQuery,
    removeQuery,
    duplicateQuery,
    toggleQueryVisibility,
    toggleQueryCollapse,
  };
}
