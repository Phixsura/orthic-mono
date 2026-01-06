import { NavLink, useLocation } from 'react-router-dom';
import { cn } from '@/lib/utils';
import { useAuthStore } from '@/stores/auth';
import { useTheme } from '@/contexts/ThemeContext';
import {
  LayoutDashboard,
  Layers,
  BarChart3,
  FileText,
  Settings,
  LogOut,
  ChevronDown,
  Building2,
  Sparkles,
} from 'lucide-react';
import { useState } from 'react';
import { WorkspaceSwitcher } from './WorkspaceSwitcher';

interface NavItem {
  name: string;
  path: string;
  icon: React.ReactNode;
}

const navItems: NavItem[] = [
  { name: 'Dashboard', path: '/', icon: <LayoutDashboard className="h-5 w-5" /> },
  { name: 'Gateway', path: '/gateway', icon: <Layers className="h-5 w-5" /> },
  { name: 'Usage', path: '/usage', icon: <BarChart3 className="h-5 w-5" /> },
  { name: 'Logs', path: '/logs', icon: <FileText className="h-5 w-5" /> },
  { name: 'Settings', path: '/settings', icon: <Settings className="h-5 w-5" /> },
];

export function Sidebar() {
  const location = useLocation();
  const { theme } = useTheme();
  const { user, currentOrganization, organizations, logout } = useAuthStore();
  const [orgDropdownOpen, setOrgDropdownOpen] = useState(false);

  const handleLogout = async () => {
    try {
      logout();
    } catch (error) {
      console.error('Logout failed:', error);
    }
  };

  return (
    <aside
      className={cn(
        'flex h-screen w-64 flex-col py-3 pl-3',
        theme.sidebar_bg
      )}
    >
      <div className="flex h-full flex-col">
        {/* Logo */}
        <div className="flex items-center gap-3 px-4 py-3">
          <div className={cn(
            'flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br shadow-lg',
            theme.accent_gradient
          )}>
            <Sparkles className="h-5 w-5 text-white" />
          </div>
          <div>
            <h1 className={cn('text-lg font-bold', theme.text_primary)}>Orthic</h1>
            <p className={cn('text-xs', theme.text_tertiary)}>AI Gateway</p>
          </div>
        </div>

        {/* Organization Selector */}
        {organizations.length > 0 && (
          <div className="px-3 py-2">
            <button
              onClick={() => setOrgDropdownOpen(!orgDropdownOpen)}
              className={cn(
                'flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-left transition-all',
                theme.sidebar_item_hover
              )}
            >
              <div className="flex items-center gap-3">
                <div className={cn(
                  'flex h-8 w-8 items-center justify-center rounded-lg',
                  theme.tag_bg
                )}>
                  <Building2 className={cn('h-4 w-4', theme.accent_color)} />
                </div>
                <div className="min-w-0">
                  <p className={cn('truncate text-sm font-medium', theme.text_primary)}>
                    {currentOrganization?.name || 'Select Org'}
                  </p>
                  <p className={cn('truncate text-xs', theme.text_tertiary)}>
                    {currentOrganization?.role || 'No role'}
                  </p>
                </div>
              </div>
              <ChevronDown
                className={cn(
                  'h-4 w-4 transition-transform',
                  theme.text_tertiary,
                  orgDropdownOpen && 'rotate-180'
                )}
              />
            </button>

            {/* Org Dropdown */}
            {orgDropdownOpen && (
              <div className={cn(
                'mt-2 rounded-xl py-1 shadow-lg',
                theme.card_bg,
                theme.border_base,
                'border'
              )}>
                {organizations.map((org) => (
                  <button
                    key={org.id}
                    onClick={() => {
                      useAuthStore.getState().setCurrentOrganization(org);
                      setOrgDropdownOpen(false);
                    }}
                    className={cn(
                      'flex w-full items-center gap-3 px-3 py-2 text-left text-sm',
                      theme.sidebar_item_hover,
                      currentOrganization?.id === org.id && theme.sidebar_item_active
                    )}
                  >
                    <Building2 className={cn('h-4 w-4', theme.text_tertiary)} />
                    <span className={theme.text_secondary}>{org.name}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Workspace Selector */}
        <WorkspaceSwitcher />

        {/* Navigation */}
        <nav className="flex-1 overflow-y-auto px-3 py-2">
          <ul className="space-y-1">
            {navItems.map((item) => {
              const isActive =
                item.path === '/' ? location.pathname === '/' : location.pathname.startsWith(item.path);

              return (
                <li key={item.path}>
                  <NavLink
                    to={item.path}
                    className={cn(
                      'flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-all',
                      isActive
                        ? theme.sidebar_item_active
                        : cn(theme.text_secondary, theme.sidebar_item_hover)
                    )}
                  >
                    {item.icon}
                    {item.name}
                  </NavLink>
                </li>
              );
            })}
          </ul>
        </nav>

        {/* User Section */}
        <div className={cn('px-3 py-2', theme.border_base)}>
          <div className="flex items-center gap-3 px-2">
            <div className={cn(
              'flex h-10 w-10 items-center justify-center rounded-full bg-gradient-to-br',
              theme.accent_gradient
            )}>
              <span className="text-sm font-medium text-white">
                {user?.display_name?.charAt(0) || user?.email?.charAt(0) || 'U'}
              </span>
            </div>
            <div className="min-w-0 flex-1">
              <p className={cn('truncate text-sm font-medium', theme.text_primary)}>
                {user?.display_name || 'User'}
              </p>
              <p className={cn('truncate text-xs', theme.text_tertiary)}>{user?.email}</p>
            </div>
            <button
              onClick={handleLogout}
              className={cn(
                'rounded-lg p-2 transition-colors',
                theme.text_tertiary,
                theme.sidebar_item_hover
              )}
              title="Logout"
            >
              <LogOut className="h-5 w-5" />
            </button>
          </div>
        </div>
      </div>
    </aside>
  );
}
