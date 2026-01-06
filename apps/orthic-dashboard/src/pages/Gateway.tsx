import { useState, useEffect } from 'react';
import { useSearchParams, useNavigate } from 'react-router-dom';
import { Key, GitBranch, Cpu } from 'lucide-react';
import { cn } from '@/lib/utils';

import { ApiKeysContent } from './gateway/ApiKeysContent';
import { RoutesContent } from './gateway/RoutesContent';
import { ProvidersContent } from './gateway/ProvidersContent';

type TabId = 'api-keys' | 'providers' | 'routes';

interface Tab {
  id: TabId;
  name: string;
  icon: React.ReactNode;
}

// Order: API Keys -> Providers -> Routes (logical flow)
const tabs: Tab[] = [
  {
    id: 'api-keys',
    name: 'API Keys',
    icon: <Key className="h-4 w-4" />,
  },
  {
    id: 'providers',
    name: 'Providers',
    icon: <Cpu className="h-4 w-4" />,
  },
  {
    id: 'routes',
    name: 'Routes',
    icon: <GitBranch className="h-4 w-4" />,
  },
];

export function GatewayPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const navigate = useNavigate();

  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && tabs.some(t => t.id === tabParam) ? tabParam : 'api-keys'
  );

  const handleTabChange = (tabId: TabId) => {
    setActiveTab(tabId);
    setSearchParams({ tab: tabId });
  };

  useEffect(() => {
    if (tabParam && tabs.some(t => t.id === tabParam)) {
      setActiveTab(tabParam);
    }
  }, [tabParam]);

  const handleNavigateToRouteCreate = () => {
    navigate('/gateway/routes/create');
  };

  return (
    <div className="space-y-6">
      {/* Tab Navigation - Clean underline style */}
      <div className="border-b border-gray-200 dark:border-gray-700">
        <nav className="-mb-px flex space-x-8" aria-label="Gateway tabs">
          {tabs.map((tab) => {
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => handleTabChange(tab.id)}
                className={cn(
                  'group inline-flex items-center gap-2 border-b-2 px-1 py-4 text-sm font-medium transition-colors',
                  isActive
                    ? 'border-primary-500 text-primary-600 dark:text-primary-400'
                    : 'border-transparent text-gray-500 hover:border-gray-300 hover:text-gray-700 dark:text-gray-400 dark:hover:border-gray-600 dark:hover:text-gray-300'
                )}
              >
                <span className={cn(
                  'transition-colors',
                  isActive
                    ? 'text-primary-500'
                    : 'text-gray-400 group-hover:text-gray-500 dark:text-gray-500 dark:group-hover:text-gray-400'
                )}>
                  {tab.icon}
                </span>
                {tab.name}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Tab Content */}
      <div>
        {activeTab === 'api-keys' && <ApiKeysContent />}
        {activeTab === 'providers' && <ProvidersContent />}
        {activeTab === 'routes' && <RoutesContent onNavigateToCreate={handleNavigateToRouteCreate} />}
      </div>
    </div>
  );
}
