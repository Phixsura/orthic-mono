import { useState, useEffect } from 'react';
import { useSearchParams } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Zap, Activity } from 'lucide-react';
import { cn } from '@/lib/utils';

import { RealRequestPage } from './playground/RealRequest';
import { SyntheticTrafficPage } from './playground/SyntheticTraffic';

type TabId = 'real-request' | 'synthetic';

interface Tab {
  id: TabId;
  nameKey: string;
  icon: React.ReactNode;
  descriptionKey: string;
}

const tabs: Tab[] = [
  {
    id: 'real-request',
    nameKey: 'playground.chat',
    icon: <Zap className="h-4 w-4" />,
    descriptionKey: 'playground.subtitle',
  },
  {
    id: 'synthetic',
    nameKey: 'playground.synthetic',
    icon: <Activity className="h-4 w-4" />,
    descriptionKey: 'playground.syntheticDesc',
  },
];

export function PlaygroundPage() {
  const { t } = useTranslation();
  const [searchParams, setSearchParams] = useSearchParams();

  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && tabs.some((tab) => tab.id === tabParam) ? tabParam : 'real-request'
  );

  const handleTabChange = (tabId: TabId) => {
    setActiveTab(tabId);
    setSearchParams({ tab: tabId });
  };

  useEffect(() => {
    if (tabParam && tabs.some((tab) => tab.id === tabParam)) {
      setActiveTab(tabParam);
    }
  }, [tabParam]);

  return (
    <div className="space-y-6">
      {/* Header */}
      <div>
        <h1 className="text-2xl font-bold text-slate-900">{t('playground.title')}</h1>
        <p className="text-slate-500 mt-1">
          {t('playground.subtitle')}
        </p>
      </div>

      {/* Tab Navigation */}
      <div className="border-b border-slate-200">
        <nav className="-mb-px flex space-x-8" aria-label="Playground tabs">
          {tabs.map((tab) => {
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => handleTabChange(tab.id)}
                className={cn(
                  'group inline-flex items-center gap-2 border-b-2 px-1 py-4 text-sm font-medium transition-colors',
                  isActive
                    ? 'border-indigo-500 text-indigo-600'
                    : 'border-transparent text-slate-500 hover:border-slate-300 hover:text-slate-700'
                )}
              >
                <span
                  className={cn(
                    'transition-colors',
                    isActive
                      ? 'text-indigo-500'
                      : 'text-slate-400 group-hover:text-slate-500'
                  )}
                >
                  {tab.icon}
                </span>
                {t(tab.nameKey)}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Tab Content */}
      <div>
        {activeTab === 'real-request' && <RealRequestPage />}
        {activeTab === 'synthetic' && <SyntheticTrafficPage />}
      </div>
    </div>
  );
}
