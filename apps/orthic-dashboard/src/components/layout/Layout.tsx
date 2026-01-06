import { Outlet } from 'react-router-dom';
import { Sidebar } from './Sidebar';
import { Header } from './Header';
import { useTheme } from '@/contexts/ThemeContext';
import { ThemePalette } from '@/components/ui/ThemePalette';
import { cn } from '@/lib/utils';

export function Layout() {
  const { theme } = useTheme();

  return (
    <div
      className={cn(
        'flex h-screen overflow-hidden transition-colors duration-500',
        theme.app_bg
      )}
      style={theme.app_bg_style}
    >
      <Sidebar />
      <main className="flex-1 p-3 pl-0 overflow-hidden">
        <div
          className={cn(
            'h-full rounded-[24px] overflow-hidden flex flex-col',
            theme.card_bg,
            theme.shadow_card
          )}
        >
          <Header />
          <div className="flex-1 overflow-y-auto">
            <div className="max-w-7xl mx-auto px-8 py-8">
              <Outlet />
            </div>
          </div>
        </div>
      </main>
      <ThemePalette />
    </div>
  );
}
