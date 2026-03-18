import { NavLink, useLocation } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { useAuthStore } from '@/stores/auth';
import { consoleApi } from '@/api/client';
import {
  Layers,
  BarChart3,
  FileText,
  Settings,
  LogOut,
  Activity,
  LucideIcon,
  Zap,
  Link2,
  ClipboardList,
  Bell,
  Users,
  MessageSquare,
  Database,
  Wallet,
  FileCode,
} from 'lucide-react';

interface NavItem {
  nameKey: string;
  path: string;
  icon: LucideIcon;
}

const navItems: NavItem[] = [
  { nameKey: 'nav.metrics', path: '/metrics', icon: BarChart3 },
  { nameKey: 'nav.gateway', path: '/gateway', icon: Layers },
  { nameKey: 'nav.logs', path: '/logs', icon: FileText },
  { nameKey: 'nav.sessions', path: '/sessions', icon: MessageSquare },
  { nameKey: 'nav.modelCatalog', path: '/model-catalog', icon: Database },
  { nameKey: 'nav.budget', path: '/budget', icon: Wallet },
  { nameKey: 'nav.prompts', path: '/prompts', icon: FileCode },
  { nameKey: 'nav.playground', path: '/playground', icon: Activity },
  { nameKey: 'nav.settings', path: '/settings', icon: Settings },
  { nameKey: 'nav.webhooks', path: '/webhooks', icon: Link2 },
  { nameKey: 'nav.auditLog', path: '/audit-log', icon: ClipboardList },
  { nameKey: 'nav.alerts', path: '/alerts', icon: Bell },
  { nameKey: 'nav.users', path: '/users', icon: Users },
];

export function Sidebar() {
  const { t } = useTranslation();
  const location = useLocation();
  const { user, logout } = useAuthStore();

  const { data: isHealthy } = useQuery({
    queryKey: ['health'],
    queryFn: async () => {
      try {
        await consoleApi.get('/health');
        return true;
      } catch {
        return false;
      }
    },
    refetchInterval: 60000,
    staleTime: 30000,
  });

  const handleLogout = async () => {
    try {
      logout();
    } catch (error) {
      console.error('Logout failed:', error);
    }
  };

  return (
    <aside className="w-64 bg-white border-r border-slate-200 flex flex-col p-4 overflow-y-auto h-screen flex-shrink-0">
      {/* Logo Area */}
      <div className="flex items-center gap-3 px-4 py-6 mb-4">
        <div className="bg-indigo-600 p-2 rounded-lg">
          <Activity className="text-white w-5 h-5" />
        </div>
        <div>
          <h1 className="text-xl font-bold text-slate-900">Orthic Gateway</h1>
          <div className="text-xs text-slate-500 flex items-center gap-1">
            <span className={`w-2 h-2 rounded-full ${isHealthy === false ? 'bg-rose-500' : 'bg-emerald-500'}`} />
            {isHealthy === false ? t('nav.systemDegraded', 'Degraded') : t('nav.systemOperational')}
          </div>
        </div>
      </div>

      {/* Navigation */}
      <nav className="flex-1 space-y-1">
        {navItems.map((item) => {
          const isActive = location.pathname.startsWith(item.path);

          return (
            <NavLink
              key={item.path}
              to={item.path}
              className={cn(
                'w-full flex items-center gap-3 px-4 py-3 rounded-xl text-sm font-medium transition-all',
                isActive
                  ? 'bg-indigo-50 text-indigo-700 shadow-sm border border-indigo-100'
                  : 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'
              )}
            >
              <item.icon
                className={cn(
                  'w-5 h-5',
                  isActive ? 'text-indigo-600' : 'text-slate-400'
                )}
              />
              {t(item.nameKey)}
            </NavLink>
          );
        })}
      </nav>

      {/* Pro Feature Card */}
      <div className="mt-auto pt-6 border-t border-slate-100">
        <div className="bg-gradient-to-br from-indigo-500 to-purple-600 rounded-xl p-4 text-white">
          <h4 className="font-semibold text-sm mb-1 flex items-center gap-2">
            <Zap className="w-4 h-4" /> {t('sidebar.proFeature')}
          </h4>
          <p className="text-xs opacity-90 mb-3">
            {t('sidebar.proFeatureDesc')}
          </p>
          <NavLink
            to="/playground"
            className="w-full block text-center py-1.5 bg-white/20 hover:bg-white/30 rounded-lg text-xs font-medium transition-colors"
          >
            {t('common.configure')}
          </NavLink>
        </div>

        {/* User Profile */}
        <div className="flex items-center gap-3 p-3 mt-4 rounded-xl bg-slate-50">
          {/* Avatar */}
          <div className="w-9 h-9 rounded-full bg-gradient-to-br from-indigo-500 to-purple-500 flex items-center justify-center border border-white/20">
            <span className="text-sm font-medium text-white">
              {user?.display_name?.charAt(0) || user?.email?.charAt(0) || 'U'}
            </span>
          </div>
          {/* User Info */}
          <div className="flex-1 min-w-0">
            <p className="text-sm text-slate-900 font-medium truncate">
              {user?.display_name || t('common.user')}
            </p>
            <p className="text-xs text-slate-500 truncate">{user?.email}</p>
          </div>
          {/* Logout Button */}
          <button
            onClick={handleLogout}
            className="p-2 text-slate-400 hover:text-slate-700 rounded-lg hover:bg-slate-100 transition-colors"
            title={t('auth.logout')}
          >
            <LogOut size={16} />
          </button>
        </div>
      </div>
    </aside>
  );
}
