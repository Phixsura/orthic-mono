/**
 * BuiltInDashboards - Redesigned System Dashboard with 6 Tabs
 *
 * Features:
 * - 6 problem-oriented tabs: Overview, Traffic, Performance, Costs, Security, Reliability
 * - Grafana-style global filters (Route, API Key, Provider, Model, Status, Time)
 * - Panel-based rendering using standard Panel definitions
 * - Clone entire dashboard or individual panels to custom dashboards
 * - URL-persistent filter state for sharing
 * - Fullscreen mode for focused dashboard viewing
 */

import { useState, useCallback, useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import {
  LayoutDashboard,
  Activity,
  Zap,
  DollarSign,
  Shield,
  Server,
  Users,
  Copy,
  Maximize2,
  X,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  BUILTIN_DASHBOARDS,
  type BuiltInDashboardId,
  type Panel,
} from '@/types/dashboard';
import { DashboardFilterProvider, useDashboardFilters } from '@/contexts/DashboardFilterContext';
import { GlobalFilters } from '@/components/GlobalFilters';
import { BuiltInPanelGrid } from '@/components/dashboard/BuiltInPanelGrid';
import { CloneBuiltInDialog } from '../Custom/components/CloneBuiltInDialog';
import { ClonePanelDialog } from '../Custom/components/ClonePanelDialog';

// ==================== Tab Configuration ====================

interface TabConfig {
  id: BuiltInDashboardId;
  labelKey: string;
  icon: React.ElementType;
  color: string;
}

const tabs: TabConfig[] = [
  {
    id: 'overview',
    labelKey: 'metrics.overview',
    icon: LayoutDashboard,
    color: 'text-blue-500',
  },
  {
    id: 'traffic',
    labelKey: 'metrics.traffic',
    icon: Activity,
    color: 'text-green-500',
  },
  {
    id: 'performance',
    labelKey: 'metrics.performance',
    icon: Zap,
    color: 'text-amber-500',
  },
  {
    id: 'costs',
    labelKey: 'metrics.costs',
    icon: DollarSign,
    color: 'text-purple-500',
  },
  {
    id: 'security',
    labelKey: 'metrics.security',
    icon: Shield,
    color: 'text-red-500',
  },
  {
    id: 'reliability',
    labelKey: 'metrics.reliability',
    icon: Server,
    color: 'text-cyan-500',
  },
  {
    id: 'end-users',
    labelKey: 'metrics.endUsers',
    icon: Users,
    color: 'text-indigo-500',
  },
];

// ==================== Main Component ====================

function BuiltInDashboardsContent() {
  const { t } = useTranslation();
  const { setTabChangeHandler } = useDashboardFilters();
  const containerRef = useRef<HTMLDivElement>(null);

  // Active tab state
  const [activeTab, setActiveTab] = useState<BuiltInDashboardId>('overview');

  // Fullscreen state
  const [isFullscreen, setIsFullscreen] = useState(false);

  // Clone dashboard dialog
  const [showCloneDashboardDialog, setShowCloneDashboardDialog] = useState(false);

  // Clone panel dialog
  const [showClonePanelDialog, setShowClonePanelDialog] = useState(false);
  const [panelToClone, setPanelToClone] = useState<Panel | null>(null);

  // Get current dashboard config
  const currentDashboard = BUILTIN_DASHBOARDS[activeTab];

  // Fullscreen handlers
  const enterFullscreen = useCallback(async () => {
    try {
      if (containerRef.current) {
        await containerRef.current.requestFullscreen();
        setIsFullscreen(true);
      }
    } catch (err) {
      console.error('Failed to enter fullscreen:', err);
    }
  }, []);

  const exitFullscreen = useCallback(async () => {
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      }
      setIsFullscreen(false);
    } catch (err) {
      console.error('Failed to exit fullscreen:', err);
    }
  }, []);

  // Listen for fullscreen change events (e.g., user presses Escape)
  useEffect(() => {
    const handleFullscreenChange = () => {
      setIsFullscreen(!!document.fullscreenElement);
    };
    document.addEventListener('fullscreenchange', handleFullscreenChange);
    return () => document.removeEventListener('fullscreenchange', handleFullscreenChange);
  }, []);

  // Register tab change handler for drilldown
  useEffect(() => {
    const handler = (tab: string) => {
      const validTabs: BuiltInDashboardId[] = ['overview', 'traffic', 'performance', 'costs', 'security', 'reliability', 'end-users'];
      if (validTabs.includes(tab as BuiltInDashboardId)) {
        setActiveTab(tab as BuiltInDashboardId);
      }
    };
    setTabChangeHandler(handler);
    return () => setTabChangeHandler(undefined);
  }, [setTabChangeHandler]);

  // Handler: Clone individual panel
  const handleClonePanel = useCallback((panel: Panel) => {
    setPanelToClone(panel);
    setShowClonePanelDialog(true);
  }, []);

  // Handler: Clone entire dashboard
  const handleCloneDashboard = useCallback(() => {
    setShowCloneDashboardDialog(true);
  }, []);

  return (
    <div
      ref={containerRef}
      className={cn(
        'h-full flex flex-col',
        isFullscreen && 'bg-slate-100 dark:bg-slate-900'
      )}
    >
      {/* Global Filters - always visible */}
      <GlobalFilters />

      {/* Tab Bar - always visible */}
      <div className="flex items-center justify-between border-b border-gray-200 dark:border-gray-700 bg-white dark:bg-gray-800 px-4 h-10 relative z-10">
        {/* Tabs */}
        <div className="flex overflow-x-auto">
          {tabs.map((tab) => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                role="tab"
                aria-selected={isActive}
                aria-controls={`tabpanel-${tab.id}`}
                className={cn(
                  'flex items-center gap-2 px-4 h-10 text-sm font-medium whitespace-nowrap border-b-2 transition-colors cursor-pointer',
                  'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 focus-visible:ring-offset-2',
                  isActive
                    ? 'border-primary-600 text-primary-600 dark:border-primary-400 dark:text-primary-400'
                    : 'border-transparent text-gray-500 hover:text-gray-700 hover:border-gray-300 dark:text-gray-400 dark:hover:text-gray-200'
                )}
              >
                <Icon className={cn('w-4 h-4', isActive && tab.color)} />
                {t(tab.labelKey)}
              </button>
            );
          })}
        </div>

        {/* Action Buttons */}
        <div className="flex items-center gap-2">
          {/* Fullscreen Toggle Button - prominent when in fullscreen */}
          {isFullscreen ? (
            <button
              onClick={exitFullscreen}
              className="flex items-center gap-1.5 px-2.5 py-1 text-sm font-medium text-white bg-rose-500 hover:bg-rose-600 dark:bg-rose-600 dark:hover:bg-rose-700 rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-rose-500/50"
              title={t('metrics.exitFullscreen', 'Exit Fullscreen')}
              aria-label={t('metrics.exitFullscreen', 'Exit Fullscreen')}
            >
              <X className="w-4 h-4" />
              <span>{t('metrics.exitFullscreen', 'Exit Fullscreen')}</span>
            </button>
          ) : (
            <button
              onClick={enterFullscreen}
              className="flex items-center gap-1.5 px-2.5 py-1 text-sm text-gray-600 hover:text-gray-900 dark:text-gray-400 dark:hover:text-gray-200 hover:bg-gray-100 dark:hover:bg-gray-700 rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
              title={t('metrics.fullscreen', 'Fullscreen')}
              aria-label={t('metrics.fullscreen', 'Fullscreen')}
            >
              <Maximize2 className="w-4 h-4" />
              <span className="hidden lg:inline">{t('metrics.fullscreen', 'Fullscreen')}</span>
            </button>
          )}

          {/* Clone Dashboard Button */}
          <button
            onClick={handleCloneDashboard}
            className="flex items-center gap-1.5 px-2.5 py-1 text-sm text-gray-600 hover:text-gray-900 dark:text-gray-400 dark:hover:text-gray-200 hover:bg-gray-100 dark:hover:bg-gray-700 rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
            title={t('metrics.cloneToCustom', 'Clone to Custom Dashboard')}
            aria-label={t('metrics.cloneToCustom', 'Clone to Custom Dashboard')}
          >
            <Copy className="w-4 h-4" />
            <span className="hidden sm:inline">{t('metrics.cloneDashboard', 'Clone Dashboard')}</span>
          </button>
        </div>
      </div>

      {/* Dashboard Content */}
      <div className="flex-1 overflow-hidden">
        <BuiltInPanelGrid
          dashboardId={activeTab}
          panels={currentDashboard.panels}
          onClonePanel={handleClonePanel}
        />
      </div>

      {/* Clone Dashboard Dialog */}
      <CloneBuiltInDialog
        isOpen={showCloneDashboardDialog}
        onClose={() => setShowCloneDashboardDialog(false)}
        builtInType={activeTab}
      />

      {/* Clone Panel Dialog */}
      {panelToClone && (
        <ClonePanelDialog
          isOpen={showClonePanelDialog}
          onClose={() => {
            setShowClonePanelDialog(false);
            setPanelToClone(null);
          }}
          panel={panelToClone}
        />
      )}
    </div>
  );
}

// ==================== Exported Component with Provider ====================

export function BuiltInDashboards() {
  return (
    <DashboardFilterProvider persistToUrl>
      <BuiltInDashboardsContent />
    </DashboardFilterProvider>
  );
}

export default BuiltInDashboards;
