import { useState, useEffect, useMemo, useCallback } from 'react';
import { useSearchParams, useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Key, GitBranch, Cpu, Settings2 } from 'lucide-react';
import { cn } from '@/lib/utils';
import { apiKeysApi, providersApi, routesApi } from '@/api/console';

import { ApiKeysContent } from './gateway/ApiKeysContent';
import { RoutesContent } from './gateway/RoutesContent';
import { ProvidersContent } from './gateway/ProvidersContent';

type TabId = 'api-keys' | 'providers' | 'routes';

interface Tab {
  id: TabId;
  nameKey: string;
  descriptionKey: string;
  icon: React.ComponentType<{ className?: string }>;
}

const tabs: Tab[] = [
  {
    id: 'api-keys',
    nameKey: 'gateway.apiKeys',
    descriptionKey: 'gateway.apiKeysDesc',
    icon: Key,
  },
  {
    id: 'providers',
    nameKey: 'gateway.providers',
    descriptionKey: 'gateway.providersDesc',
    icon: Cpu,
  },
  {
    id: 'routes',
    nameKey: 'gateway.routes',
    descriptionKey: 'gateway.routesDesc',
    icon: GitBranch,
  },
];

export function GatewayPage() {
  const { t } = useTranslation();
  const [searchParams, setSearchParams] = useSearchParams();
  const navigate = useNavigate();

  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && tabs.some(t => t.id === tabParam) ? tabParam : 'api-keys'
  );

  // Fetch counts for summary
  const { data: keysData, error: keysError } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list(),
  });

  const { data: providersData, error: providersError } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });

  const { data: routesData, error: routesError } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });

  const counts = useMemo(() => ({
    'api-keys': keysData?.data?.length ?? 0,
    'providers': providersData?.data?.length ?? 0,
    'routes': routesData?.data?.length ?? 0,
  }), [keysData?.data?.length, providersData?.data?.length, routesData?.data?.length]);

  const activeCounts = useMemo(() => ({
    'api-keys': keysData?.data?.filter(k => k.enabled).length ?? 0,
    'providers': providersData?.data?.filter(p => p.enabled).length ?? 0,
    'routes': routesData?.data?.filter(r => r.enabled).length ?? 0,
  }), [keysData?.data, providersData?.data, routesData?.data]);

  const handleTabChange = (tabId: TabId) => {
    setActiveTab(tabId);
    setSearchParams({ tab: tabId });
  };

  useEffect(() => {
    if (tabParam && tabs.some(t => t.id === tabParam)) {
      setActiveTab(tabParam);
    }
  }, [tabParam]);

  const handleNavigateToRouteCreate = useCallback(() => {
    navigate('/gateway/routes/create');
  }, [navigate]);

  const activeTabData = tabs.find(t => t.id === activeTab)!;

  return (
    <div className="space-y-6">
      {/* Page Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">{t('gateway.title')}</h1>
          <p className="mt-1 text-sm text-slate-600">
            {t('gateway.apiKeysDesc')}, {t('gateway.providersDesc')}, {t('gateway.routesDesc')}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => navigate('/settings')}
            className="inline-flex items-center gap-2 rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm font-medium text-slate-700 shadow-sm hover:bg-slate-50 transition-colors"
          >
            <Settings2 className="h-4 w-4" />
            {t('settings.title')}
          </button>
        </div>
      </div>

      {/* Tab Navigation - Card Style */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {tabs.map((tab) => {
          const isActive = activeTab === tab.id;
          const Icon = tab.icon;
          const count = counts[tab.id];
          const activeCount = activeCounts[tab.id];

          return (
            <button
              key={tab.id}
              onClick={() => handleTabChange(tab.id)}
              className={cn(
                'relative flex items-center gap-4 rounded-xl border-2 p-4 text-left transition-all',
                isActive
                  ? 'border-indigo-500 bg-indigo-50/50 shadow-sm'
                  : 'border-slate-200 bg-white hover:border-slate-300 hover:bg-slate-50'
              )}
            >
              <div className={cn(
                'flex h-12 w-12 items-center justify-center rounded-xl',
                isActive ? 'bg-indigo-500 text-white' : 'bg-slate-100 text-slate-500'
              )}>
                <Icon className="h-6 w-6" />
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  <h3 className={cn(
                    'font-semibold',
                    isActive ? 'text-indigo-900' : 'text-slate-900'
                  )}>
                    {t(tab.nameKey)}
                  </h3>
                  <span className={cn(
                    'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium',
                    isActive
                      ? 'bg-indigo-100 text-indigo-700'
                      : 'bg-slate-100 text-slate-600'
                  )}>
                    {count}
                  </span>
                </div>
                <p className={cn(
                  'mt-0.5 text-sm',
                  isActive ? 'text-indigo-600' : 'text-slate-500'
                )}>
                  {t(tab.descriptionKey)}
                </p>
                {count > 0 && (
                  <p className={cn(
                    'mt-1 text-xs',
                    isActive ? 'text-indigo-500' : 'text-slate-400'
                  )}>
                    {activeCount} {t('common.active')}
                  </p>
                )}
              </div>
              {isActive && (
                <div className="absolute -bottom-px left-1/2 h-0.5 w-12 -translate-x-1/2 rounded-full bg-indigo-500" />
              )}
            </button>
          );
        })}
      </div>

      {/* Active Tab Header */}
      <div className="flex items-center gap-3 border-b border-slate-200 pb-4">
        <div className={cn(
          'flex h-8 w-8 items-center justify-center rounded-lg',
          'bg-indigo-100 text-indigo-600'
        )}>
          <activeTabData.icon className="h-4 w-4" />
        </div>
        <div>
          <h2 className="font-semibold text-slate-900">{t(activeTabData.nameKey)}</h2>
          <p className="text-xs text-slate-500">{t(activeTabData.descriptionKey)}</p>
        </div>
      </div>

      {/* Error Banner */}
      {(keysError || providersError || routesError) && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {t('gateway.fetchError', 'Failed to load gateway data. Please check your connection and try again.')}
        </div>
      )}

      {/* Tab Content */}
      <div>
        {activeTab === 'api-keys' && <ApiKeysContent />}
        {activeTab === 'providers' && <ProvidersContent />}
        {activeTab === 'routes' && <RoutesContent onNavigateToCreate={handleNavigateToRouteCreate} />}
      </div>
    </div>
  );
}
