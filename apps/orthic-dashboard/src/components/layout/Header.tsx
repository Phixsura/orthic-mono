import { useLocation } from 'react-router-dom';
import { Bell, Search, HelpCircle } from 'lucide-react';
import { Button } from '@/components/ui';

const pageTitles: Record<string, { title: string; description: string }> = {
  '/': { title: 'Dashboard', description: 'Overview of your API usage and performance' },
  '/gateway': { title: 'Gateway', description: 'Manage API keys, routes, and providers' },
  '/usage': { title: 'Usage', description: 'View usage statistics and analytics' },
  '/logs': { title: 'Logs', description: 'View request logs and debugging info' },
  '/settings': { title: 'Settings', description: 'Configure your account settings' },
};

export function Header() {
  const location = useLocation();
  const pageInfo = pageTitles[location.pathname] || { title: 'Page', description: '' };

  return (
    <header className="sticky top-0 z-30 flex h-16 items-center justify-between border-b border-gray-200 bg-white/80 px-6 backdrop-blur-sm dark:border-gray-700 dark:bg-gray-800/80">
      {/* Page Title */}
      <div>
        <h1 className="text-lg font-semibold text-gray-900 dark:text-white">{pageInfo.title}</h1>
        <p className="text-sm text-gray-500 dark:text-gray-400">{pageInfo.description}</p>
      </div>

      {/* Actions */}
      <div className="flex items-center gap-3">
        {/* Search */}
        <div className="relative hidden md:block">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
          <input
            type="text"
            placeholder="Search..."
            className="h-9 w-64 rounded-lg border border-gray-300 bg-gray-50 pl-9 pr-4 text-sm placeholder-gray-400 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/20 dark:border-gray-600 dark:bg-gray-700 dark:text-gray-100"
          />
        </div>

        {/* Help */}
        <Button variant="ghost" size="sm" className="hidden md:flex">
          <HelpCircle className="h-5 w-5" />
        </Button>

        {/* Notifications */}
        <Button variant="ghost" size="sm" className="relative">
          <Bell className="h-5 w-5" />
          <span className="absolute right-1 top-1 h-2 w-2 rounded-full bg-error-500" />
        </Button>
      </div>
    </header>
  );
}
