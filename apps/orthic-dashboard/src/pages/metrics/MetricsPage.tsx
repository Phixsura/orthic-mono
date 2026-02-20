/**
 * MetricsPage - Main metrics page with dual-entry system
 *
 * Provides two entry points:
 * 1. Built-in Dashboards: System-provided default monitoring panels
 * 2. Custom Dashboards: User-created project folders with dashboards
 */

import { NavLink, Outlet, useLocation, Navigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { LayoutDashboard, FolderPlus } from 'lucide-react';
import { cn } from '@/lib/utils';

const tabClass = ({ isActive }: { isActive: boolean }) =>
  cn(
    'flex items-center gap-2 px-4 h-10 text-sm font-medium border-b-2 transition-colors',
    isActive
      ? 'border-primary-600 text-primary-600 dark:border-primary-400 dark:text-primary-400'
      : 'border-transparent text-gray-500 hover:text-gray-700 hover:border-gray-300 dark:text-gray-400 dark:hover:text-gray-300'
  );

export function MetricsPage() {
  const { t } = useTranslation();
  const location = useLocation();

  // Redirect /metrics to /metrics/builtin if at exact path
  if (location.pathname === '/metrics') {
    return <Navigate to="/metrics/builtin" replace />;
  }

  return (
    <div className="h-full flex flex-col">
      {/* Top navigation tabs */}
      <div className="h-10 border-b border-gray-200 dark:border-gray-700 bg-white dark:bg-gray-800 px-4 flex items-center">
        <nav className="flex gap-1" aria-label="Dashboard type tabs">
          <NavLink to="/metrics/builtin" className={tabClass}>
            <LayoutDashboard className="w-4 h-4" />
            {t('metrics.builtInDashboards', 'Built-in Dashboards')}
          </NavLink>
          <NavLink to="/metrics/custom" className={tabClass}>
            <FolderPlus className="w-4 h-4" />
            {t('metrics.customDashboards', 'Custom Dashboards')}
          </NavLink>
        </nav>
      </div>

      {/* Sub-route content */}
      <div className="flex-1 overflow-hidden bg-gray-50 dark:bg-gray-900">
        <Outlet />
      </div>
    </div>
  );
}

export default MetricsPage;
